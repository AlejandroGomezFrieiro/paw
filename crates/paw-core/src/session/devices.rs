//! Devices on parts: adding, removing, parameters, states, presets and calls.

#![expect(clippy::unwrap_used, reason = "debt: pay down")]
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use crate::events::{DeviceTrouble, Item, KernelEvent as E, ParamTouched, StateApplied};
use paw_engine::{DeviceFormat, ParseError};
use super::device_view::{DevicePlugin, DeviceStatus, EditorState, HiddenParamsView, PairOutputs, TapView};
use crate::model::ids::NodeId;
use super::*;
use super::editor_steps::{WindowMove, WindowNews};

/// What `paw.api.device_find` looks for; each part is optional.
#[derive(Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct DeviceQuery {
    pub kind: Option<String>,
    pub format: Option<String>,
    pub id: Option<String>,
    pub name: Option<String>,
    pub vendor: Option<String>,
    pub all: bool,
}

/// A kind of device installed, as `paw.api.device_types` lists it.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "DeviceType")]
pub(crate) struct DeviceType<'a> {
    pub kind: &'a str,
    pub name: &'a str,
    #[schemars(with = "String")]
    pub category: paw_engine::Category,
    #[schemars(with = "String")]
    pub format: DeviceFormat,
    pub vendor: &'a str,
    pub params: Vec<ParamView<'a>>,
    pub id: &'a str,
    pub version: &'a str,
    pub features: &'a [String],
}

fn type_json(info: &paw_engine::DeviceInfo) -> DeviceType<'_> {
    DeviceType {
        kind: &info.kind,
        name: &info.name,
        category: info.category,
        format: info.format,
        vendor: &info.vendor,
        params: info.params.iter().map(ParamView::of).collect(),
        id: &info.id,
        version: &info.version,
        features: &info.features,
    }
}

/// The value now of `p`, the parameter at `i` of device `d`: what the
/// project sets, else what the plugin reports (from its own state), else
/// the default.
fn value_now(d: &crate::model::DeviceInst, live: Option<&crate::sync::LiveDevice>, i: usize, p: &ParamInfo) -> f64 {
    let reported = || live.and_then(|l| l.controller.as_ref()).and_then(|c| c.value(i));
    d.params.get(&p.key).copied().or_else(reported).unwrap_or(f64::from(p.default))
}

impl Session {
    pub(crate) fn device_types(&self) -> Vec<DeviceType<'_>> {
        self.host.registry.iter().map(|f| type_json(f.info())).collect()
    }

    /// The kinds of device that answer a query, best first: by kind (an
    /// old name of a kind too), else by the plugin's own id, else by name
    /// and vendor, else by name in any case. Each test looks only at the
    /// kinds of `format` when it is given. The list of all kinds is not
    /// made, so this is quick with many plugins.
    pub(crate) fn device_find(&self, q: &DeviceQuery) -> Vec<DeviceType<'_>> {
        // A word that names no format (`vst`) finds nothing.
        let format = q.format.as_deref().map(|f| match f.to_ascii_lowercase().as_str() {
            "built in" | "built-in" => Some(DeviceFormat::Builtin),
            other => other.parse::<DeviceFormat>().ok(),
        });
        let in_format =
            |info: &paw_engine::DeviceInfo| format.is_none_or(|f| f == Some(info.format));
        if let Some(kind) = &q.kind {
            return self
                .host.registry
                .get(kind)
                .map(|f| f.info())
                .filter(|i| in_format(i))
                .map(|i| vec![type_json(i)])
                .unwrap_or_default();
        }
        let infos = || self.host.registry.iter().map(|f| f.info()).filter(|i| in_format(i));
        let mut out: Vec<DeviceType<'_>> = Vec::new();
        if let Some(id) = q.id.as_deref().filter(|id| !id.is_empty()) {
            // A VST3 class id is written in either case.
            out.extend(infos().filter(|i| !i.id.is_empty() && i.id.eq_ignore_ascii_case(id)).map(type_json));
        }
        if out.is_empty()
            && let Some(name) = q.name.as_deref()
        {
            let vendor = q.vendor.as_deref().filter(|v| !v.is_empty());
            out.extend(
                infos()
                    .filter(|i| {
                        i.name == name && (vendor.is_none() || i.vendor.is_empty() || Some(i.vendor.as_str()) == vendor)
                    })
                    .map(type_json),
            );
            if out.is_empty() {
                out.extend(infos().filter(|i| i.name.eq_ignore_ascii_case(name)).map(type_json));
            }
        }
        if q.id.is_none() && q.name.is_none() {
            out.extend(infos().map(type_json));
        }
        out
    }

    /// Every parameter of a device with its current value, and its
    /// description.
    fn device_params<'a>(
        &'a self,
        id: Id,
        part: Id,
        d: &'a crate::model::DeviceInst,
        live: Option<&'a crate::sync::LiveDevice>,
    ) -> (BTreeMap<&'a str, f64>, Vec<ParamView<'a>>) {
        // Every parameter with its current value (`value_now`).
        let mut params = BTreeMap::new();
        let mut infos = Vec::new();
        // The parameters a lane of the part moves.
        let automated: Vec<String> = self
            .doc.project
            .part(part)
            .unwrap()
            .targeted_lanes()
            .filter_map(|(l, target)| match target {
                Target::Param { device, param } if device == id && l.enabled => Some(param),
                _ => None,
            })
            .collect();
        for (i, p) in live.map(|l| l.params.as_slice()).unwrap_or(&[]).iter().enumerate() {
            params.insert(p.key.as_str(), value_now(d, live, i, p));
            infos.push(ParamView::at(p, i, automated.contains(&p.key)));
        }
        (params, infos)
    }

    /// The name of device `d` as the user sees it: the name of its plugin,
    /// else the name that the project keeps, else its kind.
    pub(crate) fn device_shown_name<'a>(&'a self, d: &'a DeviceInst) -> &'a str {
        let info = self.host.registry.get(&d.kind).map(|f| f.info());
        info.map(|i| i.name.as_str()).or(d.name.as_deref()).unwrap_or(&d.kind)
    }

    /// Whether the device runs, and why not: the entry `status` of
    /// [`device_view`](Self::device_view), read without the rest.
    pub(crate) fn device_status(&self, id: Id) -> Result<DeviceStatus> {
        let device = self.doc.project.device(id).with_context(|| format!("no device {id}"))?;
        Ok(self.status_of(device))
    }

    /// Why device `d` cannot play: it is not installed, or its load
    /// failed. A render does not play without it (ADR 0228).
    pub(crate) fn device_failure(&self, d: &DeviceInst) -> Option<paw_engine::device::LoadFailure> {
        if self.host.registry.get(&d.kind).is_none() {
            return Some(paw_engine::device::LoadFailure {
                cause: paw_engine::device::LoadCause::NotFound,
                words: "it is not installed".into(),
            });
        }
        self.loads.failure(d.id).cloned()
    }

    fn status_of(&self, d: &DeviceInst) -> DeviceStatus {
        let live = self.host.live.get(&d.id);
        if d.offline {
            DeviceStatus::Offline
        } else if self.host.registry.get(&d.kind).is_none() {
            DeviceStatus::Missing
        } else if self.loads.loading(d.id) {
            DeviceStatus::Loading
        } else if self.loads.failure(d.id).is_some() {
            DeviceStatus::Failed
        } else if live.is_none_or(|l| l.stopped.is_some()) {
            DeviceStatus::Stopped
        } else {
            DeviceStatus::Running
        }
    }

    pub(crate) fn device_view(&self, id: Id) -> Result<DeviceView<'_>> {
        let (part, index) = self
            .doc.project
            .find_device(id)
            .with_context(|| format!("no device {id}"))?;
        let owner = self.doc.project.part(part).with_context(|| format!("no part {part}"))?;
        let d = &owner.devices()[index];
        let tap = owner.chain().and_then(|c| c.tap_of(id.into())).map(|t| TapView { from: t.from.map(NodeId::get) });
        let info = self.host.registry.get(&d.kind).map(|f| f.info());
        let live = self.host.live.get(&id);
        let (mut params, param_info) = self.device_params(id, part, d, live);
        let failure = self.loads.failure(id);
        let stopped = live.and_then(|l| l.stopped.clone());
        let status = self.status_of(d);
        let editor = live
            .and_then(|l| l.controller.as_ref())
            .filter(|c| c.has_editor())
            .map(|c| if c.editor_open() { EditorState::Open } else { EditorState::Closed });
        // A device that is not running still has the values the project
        // keeps for it.
        if live.is_none() {
            for (key, value) in &d.params {
                params.insert(key.as_str(), *value);
            }
        }
        let name = self.device_shown_name(d);
        Ok(DeviceView {
            plugin: info.and_then(DevicePlugin::of),
            id: d.id,
            kind: &d.kind,
            name,
            offline: d.offline,
            format: info.map_or("", |i| i.format.as_str()),
            part,
            index: index + 1,
            bypass: d.bypass,
            params,
            overrides: &d.params,
            param_info,
            hidden_params: live
                .and_then(|l| l.controller.as_ref())
                .and_then(|c| c.hidden_params())
                .map(HiddenParamsView::from),
            meta: &d.meta,
            editor,
            missing: matches!(status, DeviceStatus::Missing),
            stopped,
            why: failure
                .map(|f| f.words.as_str())
                .or_else(|| info.is_none().then(|| self.host.registry.refused(&d.kind)).flatten()),
            cause: failure.map(|f| &f.cause),
            status,
            sidechain: d.sidechain,
            sidechain_pre: d.sidechain_pre,
            tap,
            outputs: PairOutputs(&d.outputs),
            ports: self.device_ports(id).into(),
        })
    }

    /// Add a device of `kind` to `part` and load it, with the parameters of
    /// `opts`. In a dry run the device is added and not loaded, and takes no
    /// parameters: the steps after it are worded too, and nothing reaches
    /// the engine.
    pub(crate) fn device_add(&mut self, part: Id, kind: &str, opts: DeviceOpts) -> Result<Id> {
        if self.host.registry.get(kind).is_none() {
            bail!("no device kind `{kind}`");
        }
        let id = self.doc.new_id();
        // A plugin's name, for when it is not installed.
        let name = self
            .host.registry
            .get(kind)
            .map(|f| f.info())
            .filter(|info| info.format != DeviceFormat::Builtin)
            .map(|info| info.name.clone());
        self.doc.edit(|p| {
            let t = p
                .part_mut(part)
                .with_context(|| format!("no part {part}"))?;
            let device = DeviceInst {
                id,
                kind: kind.into(),
                bypass: false,
                params: BTreeMap::new(),
                state: opts.state.clone(),
                meta: Default::default(),
                loaded: 0,
                name: name.clone(),
                offline: false,
                sidechain: None,
                sidechain_pre: false,
                outputs: BTreeMap::new(),
                param_ids: BTreeMap::new(),
                files: BTreeMap::new(),
            };
            let index = opts
                .index
                .map_or(usize::MAX, |i| i.saturating_sub(1))
                .min(t.devices().len());
            t.devices_mut()?.insert(index, Arc::new(device));
            Ok(())
        })?;
        if self.dry_running() {
            return Ok(id);
        }
        // Create it now: a plugin's parameters are only known once it exists,
        // and a plugin that fails to load should fail here, not later.
        let before = self.doc.warnings.len();
        self.flush();
        let outcome = if self.host.live.contains_key(&id) || self.loads.loading(id) {
            opts.params
                .iter()
                .try_for_each(|(name, value)| self.device_set_param(id, name, *value))
        } else {
            Err(anyhow!(
                self.doc.warnings
                    .drain(before..)
                    .next_back()
                    .unwrap_or_else(|| format!("could not load `{kind}`"))
            ))
        };
        if let Err(err) = outcome {
            self.doc.device_remove(id)?;
            return Err(err);
        }
        Ok(id)
    }



    /// A parameter of a loaded device, by key or by its display name.
    pub(super) fn param_info(&mut self, id: Id, name: &str) -> Result<ParamInfo> {
        let kind = self
            .doc.project
            .device(id)
            .with_context(|| format!("no device {id}"))?
            .kind
            .clone();
        self.flush();
        self.await_device(id);
        let Some(live) = self.host.live.get(&id) else {
            bail!("device `{kind}` is not loaded");
        };
        find_param(&live.params, name)
            .map(|at| live.params[at].clone())
            .with_context(|| format!("device `{kind}` has no parameter `{name}`"))
    }

    /// A parameter of a loaded device, by key or name: its value now and
    /// that value as the device writes it. [`param_view`](Self::param_view)
    /// gives it with its description.
    pub(crate) fn device_param(&mut self, id: Id, name: &str) -> Result<ParamNow> {
        let key = self.param_info(id, name)?.key;
        let value = {
            let d = self.doc.project.device(id).with_context(|| format!("no device {id}"))?;
            let live = self.host.live.get(&id).context("the device is not loaded")?;
            let at = live.params.iter().position(|p| p.key == key).context("the parameter is gone")?;
            value_now(d, Some(live), at, &live.params[at])
        };
        let text = self.param_text(id, &key, value)?;
        Ok(ParamNow { key, value, text })
    }

    /// The parameter that [`device_param`](Self::device_param) read, as the
    /// device's `param_info` lists it, with its value.
    pub(crate) fn param_view(&self, id: Id, now: ParamNow) -> Result<ParamView<'_>> {
        let view = self.device_view(id)?;
        let param = view.into_param(&now.key).context("the parameter is gone")?;
        Ok(param.with_value(now.value, now.text))
    }

    /// A value of a parameter as text: as the device writes it (a plugin's
    /// own "440 Hz"), else as [`ParamInfo::format`] does.
    pub(crate) fn param_text(&mut self, id: Id, name: &str, value: f64) -> Result<String> {
        let value = finite("a parameter value", value)?;
        let param = self.param_info(id, name)?;
        let live = self.host.live.get_mut(&id).context("the device is not loaded")?;
        let at = find_param(&live.params, &param.key).unwrap();
        let own = !crate::sync::is_host(&live.params, at);
        let text = live
            .controller
            .as_mut()
            .filter(|_| own)
            .and_then(|c| c.value_text(at, value));
        Ok(text.unwrap_or_else(|| param.format(value)))
    }

    /// The value a text stands for, for a parameter: as the device reads
    /// it, else as [`ParamInfo::parse`] does.
    pub(crate) fn param_parse(&mut self, id: Id, name: &str, text: &str) -> Result<f64> {
        let param = self.param_info(id, name)?;
        let live = self.host.live.get_mut(&id).context("the device is not loaded")?;
        let at = find_param(&live.params, &param.key).unwrap();
        let own = !crate::sync::is_host(&live.params, at);
        if let Some(value) = live.controller.as_mut().filter(|_| own).and_then(|c| c.text_value(at, text)) {
            return Ok(value);
        }
        param.parse(text).map_err(|err| match err {
            ParseError::NotANumber => anyhow!("`{text}` is not a value of `{}`", param.name),
            ParseError::Unit { .. } => anyhow!("{} {err}", param.name),
        })
    }

    /// Set a parameter by key, or by its display name.
    pub(crate) fn device_set_param(&mut self, id: Id, name: &str, value: f64) -> Result<()> {
        let value = finite("a parameter value", value)?;
        let param = self.param_info(id, name)?;
        let key = param.key.clone();
        let value = (value as f32).clamp(param.min, param.max) as f64;
        let touched = ParamTouched { device: id, param: key.clone(), id: param.stable_id().to_string(), from: "host".into(), value: None };
        self.doc.emit(E::ParamTouched(touched));
        if self.play.playing
            && let Some((part, _)) = self.doc.project.find_device(id)
            && self.auto_mode(part).writes()
        {
            let before = self.device_view(id)?.param(&key);
            let target = Target::Param {
                device: id,
                param: key.clone(),
            };
            self.touch(part, target, before.unwrap_or(value), value);
        }
        if let Some(before) = self.plugin_value(id, &key) {
            self.keep_param_base(id, &key, before);
        }
        let name = format!("param {id} {key}");
        self.doc.edit(|p| {
            p.device_in(id)?.params.insert(key, value);
            Ok(())
        })?;
        self.doc.swept(name);
        Ok(())
    }

    /// Ask every plugin for its state and store it in the project, so that
    /// saving, rendering and restarting the engine reproduce what is sounding.
    ///
    /// Parameters set through the project are not read back from the plugin:
    /// the project is the authority for those, and they are applied again on
    /// top of the state whenever the plugin is recreated.
    pub(crate) fn capture_states(&mut self) {
        self.flush();
        let mut captured = Vec::new();
        let mut kept = Vec::new();
        let driven = statelanes::driven(&self.doc.project);
        let ids: Vec<Id> = self.host.live.keys().copied().collect();
        for id in ids {
            // A device that stopped working has no state to give: the
            // project keeps the one it had, and its stop was told already.
            // One a state lane drives holds the lane's state, not its own.
            let owed = self.state_owed(id);
            let Some(live) = self.host.live.get_mut(&id) else {
                continue;
            };
            if live.stopped.is_some() || driven.contains(&id) {
                continue;
            }
            let attached = live.attached;
            let Some(controller) = live.controller.as_mut() else {
                continue;
            };
            if owed {
                match controller.save_state() {
                    Ok(Some(bytes)) => {
                        if let Some(state) = self.state_that_matters(id, bytes) {
                            captured.push((id, state));
                        }
                    }
                    Ok(None) => {}
                    Err(err) => self
                        .doc.warnings
                        .push(format!("could not save plugin state: {err:#}")),
                }
            }
            let Some(controller) = self.host.live.get_mut(&id).and_then(|live| live.controller.as_mut()) else {
                continue;
            };
            // The files it keeps beside its state (an ARA archive).
            if attached {
                match controller
                    .call(paw_engine::device::FILE_SAVE, &[])
                    .and_then(|packed| paw_engine::device::unpack_files(&packed))
                {
                    Ok(files) => kept.push((
                        id,
                        files
                            .into_iter()
                            .map(|(name, bytes)| (name, BASE64.encode(bytes)))
                            .collect::<BTreeMap<_, _>>(),
                    )),
                    Err(err) => self
                        .doc.warnings
                        .push(format!("could not save the files of a plugin: {err:#}")),
                }
            }
        }
        for (id, state) in captured {
            if let Some(device) = self.doc.project.device_mut(id) {
                device.state = Some(state);
            }
        }
        for (id, files) in kept {
            if let Some(device) = self.doc.project.device_mut(id) {
                device.files = files;
            }
        }
        // This is bookkeeping, not an edit: nothing for the engine to do.
        self.engine.mirror.already_has(&self.doc.project);
        self.states_kept();
    }

    /// A plugin's state as it is now, base64 encoded, for making a copy of
    /// the device with [`DeviceOpts::state`]. None for devices that keep no
    /// state beyond their parameters.
    pub(crate) fn device_state(&mut self, id: Id) -> Result<Option<String>> {
        self.doc.project
            .find_device(id)
            .with_context(|| format!("no device {id}"))?;
        self.flush();
        self.await_device(id);
        let Some(controller) = self.host.live.get_mut(&id).and_then(|l| l.controller.as_mut()) else {
            return Ok(None);
        };
        Ok(controller.save_state()?.map(|bytes| BASE64.encode(bytes)))
    }

    /// Load a preset into a device as one edit, which undo takes back: the
    /// plugin's state (base64, none for a device that keeps none), the
    /// parameters the preset sets, and its name, kept as `meta.preset`.
    /// With `factory`, the plugin first loads one of its own presets by that
    /// id, and the state it has then is what is kept.
    pub(crate) fn device_load(&mut self, id: Id, load: PresetLoad) -> Result<()> {
        self.doc.project
            .find_device(id)
            .with_context(|| format!("no device {id}"))?;
        self.flush();
        // A load before the last one's read back ended: that request is
        // not the device's any more.
        self.forget_read_back(id);
        let load_id = self.next_load_id(id);
        let first = self.trial_loads(id);
        let controller = self.host.live.get_mut(&id).and_then(|l| l.controller.as_mut());
        // What the plugin holds now goes into the step before this one, so
        // that undo comes back to it and not to an older state (in a trial,
        // what it held before the trial's first preset).
        let mut state = load.state;
        // A request that the plugin takes on in a later block: its state
        // before the request, to read the new one back after those blocks.
        let mut later = None;
        if let Some(controller) = controller {
            let held = first.then(|| controller.save_state()).and_then(|s| s.ok().flatten());
            let request = match (&load.factory, &load.call) {
                (Some(_), Some(_)) => bail!("give a preset load `factory` or `call`, not both"),
                (Some(preset), None) => Some((paw_engine::device::method::PRESET_LOAD, preset.as_bytes())),
                (None, Some(call)) => Some((call.method.as_str(), call.data.as_bytes())),
                (None, None) => None,
            };
            if let Some((method, data)) = request {
                let before = controller.save_state().ok().flatten();
                controller.call(method, data)?;
                controller.idle();
                let after = controller.save_state()?;
                state = after.as_ref().map(|bytes| BASE64.encode(bytes));
                if after == before {
                    later = Some((before, method.to_string(), data.to_vec()));
                }
            }
            if let Some(bytes) = held {
                self.keep_device_state(id, &BASE64.encode(bytes), |_| true);
            }
        } else if load.factory.is_some() {
            bail!("this device has no presets of its own");
        } else if load.call.is_some() {
            bail!("this device takes no calls");
        }
        if let Some(text) = &state {
            BASE64
                .decode(text)
                .context("a preset's state is given in base64")?;
        }
        // The plugin already holds the new state when it loaded one of its
        // own presets or answered a call.
        let already = load.factory.is_some() || load.call.is_some();
        self.doc.edit(|p| {
            let d = p.device_in(id)?;
            d.state = state;
            d.params = load.params;
            d.loaded = load_id;
            match load.name {
                Some(name) => d.meta.insert("preset".into(), Value::String(name)),
                None => d.meta.remove("preset"),
            };
            Ok(())
        })?;
        // Loading the state it gave back into it again would only cost time.
        if already && let Some(device) = self.doc.project.device(id).cloned() {
            self.engine.mirror.already_has_device(&device);
            self.doc.emit(E::DeviceChanged(Item::on(id, None)));
            self.doc.emit(E::changed());
        }
        if let Some((before, method, data)) = later {
            self.read_back_later(id, before, super::readback::Request { method, data });
        }
        Ok(())
    }

    /// Start a device again that has stopped working, or that never loaded:
    /// a new instance, with the state the project last had of it and the
    /// parameters set in the project. The project itself does not change.
    pub(crate) fn device_restart(&mut self, id: Id) -> Result<()> {
        let (part, _) = self
            .doc.project
            .find_device(id)
            .with_context(|| format!("no device {id}"))?;
        if self.doc.project.device(id).is_some_and(|d| d.offline) {
            bail!("the device is offline: set it online to start it");
        }
        self.flush();
        self.repeats.forget();
        // Take it out of the engine and put it back, behind the project's back.
        let mut without = self.doc.project.clone();
        if let Some(part) = without.part_mut(part) {
            part.retain_devices(|d| d.id != id);
        }
        self.bring_engine(Some(without));
        self.doc.dirty = true;
        let before = self.doc.events.len();
        self.flush();
        // Nothing was added to the project: say only that the device changed.
        self.doc.events.truncate(before);
        self.doc.emit(E::DeviceChanged(Item::on(id, Some(part))));
        if !self.host.live.contains_key(&id) && !self.loads.loading(id) {
            let why = self
                .doc.warnings
                .pop()
                .unwrap_or_else(|| "it could not be started".into());
            bail!("{why}");
        }
        Ok(())
    }

    /// Look at each live device once: engine faults, health, latency and what
    /// its own window changed.
    pub(super) fn scan_devices(&mut self) -> DeviceScan {
        let mut scan = DeviceScan::default();
        let playing = self.play.playing;
        for (id, live) in &mut self.host.live {
            // Any device, built in or not, that panicked or put out NaN or
            // infinity: the engine has bypassed or silenced it.
            if let Some(&slot) = self.engine.mirror.map().device_slots().get(id) {
                let fault = self
                    .engine.handle
                    .shared
                    .fault(slot, paw_engine::guard::Fault::NOT_FINITE);
                if fault.contains(paw_engine::guard::Fault::PANICKED) && live.stopped.is_none() {
                    let why =
                        "it crashed while processing; it is bypassed until restarted".to_string();
                    live.stopped = Some(why.clone());
                    scan.stopped.push((*id, why));
                }
                if fault.contains(paw_engine::guard::Fault::NOT_FINITE) {
                    scan.invalid.push(*id);
                }
            }
            let Some(controller) = live.controller.as_mut() else {
                continue;
            };
            let was_open = controller.editor_open();
            controller.idle();
            // A state given before is taken on once its controller no
            // longer waits for it (see `Controller::state_pending`).
            if let Some(seq) = live.take_state_applied() {
                scan.applied.push((*id, seq));
            }
            let Some(controller) = live.controller.as_mut() else {
                continue;
            };
            if live.stopped.is_none()
                && let Some(why) = controller.health()
            {
                live.stopped = Some(why.clone());
                scan.stopped.push((*id, why));
            }
            let latency = controller.latency();
            if latency != live.latency {
                live.latency = latency;
                scan.latency_changed = true;
            }
            let mut changes = std::mem::take(&mut live.watch.early);
            changes.extend(controller.take_changes());
            // The echo of a state it was given only mirrors the state, which
            // the project already holds: nothing was edited.
            for change in changes.iter().filter(|c| c.edit) {
                if let Some(param) = live.params.get(change.index) {
                    scan.moved.push((*id, param.key.clone(), param.stable_id().to_string(), change.value));
                    scan.window.moves.push(WindowMove {
                        device: *id,
                        key: param.key.clone(),
                        before: change.before,
                        value: change.value,
                        gesture: change.gesture,
                    });
                }
            }
            if std::mem::take(&mut live.watch.early_dirty) | controller.take_dirty() {
                scan.window.dirty.insert(*id);
            }
            let busy = !changes.is_empty()
                || controller.gesture_held()
                || self.engine.was_active(*id)
                || playing
                || scan.window.dirty.contains(id)
                || controller.editor_open();
            if controller.gesture_held() {
                scan.window.held.insert(*id);
            }
            if controller.editor_open() {
                scan.window.open.insert(*id);
            }
            if !changes.is_empty() || was_open != controller.editor_open() {
                scan.changed.push(*id);
            }
            live.watch.touched |= busy;
            live.watch.idle &= !busy;
        }
        scan
    }

    /// Tell the frontends about the parameters moved in a plugin's window and
    /// the devices that stopped or put out NaN or infinity.
    pub(super) fn emit_device_scan(&mut self, scan: &mut DeviceScan) {
        let moved = std::mem::take(&mut scan.moved);
        let stopped = std::mem::take(&mut scan.stopped);
        let invalid = std::mem::take(&mut scan.invalid);
        let applied = std::mem::take(&mut scan.applied);
        for (device, param, stable, value) in moved {
            // The parameter last moved in a plugin's own window, for
            // `:param.last` and for the frontends to show.
            let touched = ParamTouched { device, param: param.clone(), id: stable, from: "editor".into(), value: Some(value) };
            self.doc.emit(E::ParamTouched(touched));
            if let Some((part, _)) = self.doc.project.find_device(device) {
                self.touch(part, Target::Param { device, param }, value, value);
            }
        }
        for (device, why) in stopped {
            let Some((part, _)) = self.doc.project.find_device(device) else {
                continue;
            };
            let kind = self.doc.project.device(device).map_or("", |d| d.kind.as_str());
            let name = self
                .host.registry
                .get(kind)
                .map_or(kind.to_string(), |f| f.info().name.clone());
            self.doc.emit(E::DeviceStopped(DeviceTrouble { device, part, name, reason: Some(why), loading: false, cause: None, left: None }));
        }
        for device in invalid {
            let Some((part, _)) = self.doc.project.find_device(device) else {
                continue;
            };
            let kind = self.doc.project.device(device).map_or("", |d| d.kind.as_str());
            let name = self
                .host.registry
                .get(kind)
                .map_or(kind.to_string(), |f| f.info().name.clone());
            self.doc.emit(E::DeviceInvalid(DeviceTrouble { device, part, name, reason: None, loading: false, cause: None, left: None }));
        }
        for (device, seq) in applied {
            let Some((part, _)) = self.doc.project.find_device(device) else {
                continue;
            };
            let kind = self.doc.project.device(device).map_or("", |d| d.kind.as_str());
            let name = self.device_name(kind);
            self.doc.emit(E::DeviceStateApplied(StateApplied { device, part, name, seq }));
        }
    }

    /// The plugin's own changes: lining up the parts again for a new latency,
    /// and the undo steps of what a person changed in a plugin's window.
    pub(super) fn apply_device_scan(&mut self, mut scan: DeviceScan) {
        if scan.latency_changed {
            // The parts have to be lined up again.
            self.doc.dirty = true;
            self.flush();
        }
        let window = std::mem::take(&mut scan.window);
        if scan.changed.is_empty() && window.dirty.is_empty() {
            self.take_window_news(window);
            return;
        }
        self.flush();
        self.take_window_news(window);
        for id in scan.changed {
            let part = self.doc.project.find_device(id).map(|(part, _)| part);
            self.doc.emit(E::DeviceChanged(Item::on(id, part)));
        }
        self.doc.emit(E::changed());
    }

    /// Show or hide a plugin's own window. Returns whether it is open afterwards.
    pub(crate) fn device_editor(&mut self, id: Id, open: Option<bool>) -> Result<bool> {
        self.flush();
        self.await_device(id);
        let (part, _) = self
            .doc.project
            .find_device(id)
            .with_context(|| format!("no device {id}"))?;
        let part = self
            .doc.project
            .part(part)
            .map(|t| t.name.clone())
            .unwrap_or_default();
        let name = self
            .doc.project
            .device(id)
            .and_then(|d| self.host.registry.get(&d.kind))
            .map(|f| f.info().name.clone());
        let controller = self
            .host.live
            .get_mut(&id)
            .and_then(|live| live.controller.as_mut())
            .filter(|controller| controller.has_editor())
            .context("this device has no editor window")?;
        if open.unwrap_or(!controller.editor_open()) {
            controller.open_editor(&format!("{} · {part}", name.unwrap_or_default()))?;
        } else {
            controller.close_editor();
        }
        let open = controller.editor_open();
        self.doc.emit(E::DeviceChanged(Item::on(id, None)));
        self.doc.emit(E::changed());
        Ok(open)
    }

    /// Pass a script's request to the main-thread side of a device.
    /// What a plugin calls its keys (CLAP's `note-name`: a drum, a
    /// keyswitch), by pitch; nothing when it names none, is no CLAP plugin,
    /// or is not made yet. Asked as views are drawn, so it waits for nothing.
    pub(crate) fn device_note_names(&mut self, id: Id) -> BTreeMap<u8, String> {
        let clap = self
            .doc.project
            .device(id)
            .is_some_and(|d| d.kind.starts_with("clap:"));
        let Some(controller) = self
            .host.live
            .get_mut(&id)
            .and_then(|live| live.controller.as_mut())
            .filter(|_| clap)
        else {
            return BTreeMap::new();
        };
        let names: BTreeMap<String, String> = controller
            .call(paw_engine::device::method::NOTE_NAMES, &[])
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        names
            .into_iter()
            .filter_map(|(key, name)| Some((key.parse::<u8>().ok().filter(|k| *k < 128)?, name)))
            .collect()
    }

    /// A call reached device `id`. A plugin shows what the call changed in
    /// its state, which a render reads; a device with no state does not.
    fn forget_repeats_of_stateless(&mut self, id: Id) {
        if self.doc.project.device(id).is_some_and(|device| device.state.is_none()) {
            self.repeats.forget();
        }
    }

    /// Device `id` plays something else, and the project does not tell it.
    pub(crate) fn device_sound_changed(&mut self, id: Id) -> Result<()> {
        self.doc.project.device(id).with_context(|| format!("no device {id}"))?;
        self.repeats.forget();
        Ok(())
    }

    pub(crate) fn device_call(&mut self, id: Id, method: &str, data: &[u8]) -> Result<Vec<u8>> {
        self.flush();
        // A test's command for a device that loads does not wait for it.
        if let Some(answer) = self.load_test(id, method, data) {
            return answer;
        }
        self.await_device(id);
        self.touch_state(id);
        self.forget_repeats_of_stateless(id);
        let kind = &self
            .doc.project
            .device(id)
            .with_context(|| format!("no device {id}"))?
            .kind;
        self.host.live
            .get_mut(&id)
            .and_then(|live| live.controller.as_mut())
            .with_context(|| format!("device `{kind}` takes no calls"))?
            .call(method, data)
    }
}

/// What `Session::idle` found among the live devices.
#[derive(Default)]
pub(super) struct DeviceScan {
    changed: Vec<Id>,
    /// What a person did in the plugins' windows, for the undo steps.
    window: WindowNews,
    /// What was moved in a plugin's own window, for writing automation.
    moved: Vec<(Id, String, String, f64)>,
    latency_changed: bool,
    /// Plugins that have stopped working since the last look.
    stopped: Vec<(Id, String)>,
    /// Devices whose output held NaN or infinity, silenced by the engine.
    invalid: Vec<Id>,
    /// Devices that took on a state given to them, and its number.
    applied: Vec<(Id, u64)>,
}

impl Session {
    /// Give a part the chain of devices in a chain file (a `devices.json`
    /// and the `.state` files beside it). With `refer`, the part refers to
    /// the file and keeps no copy until the chain's first edit; without, the
    /// devices are the part's own at once. A lane of a device that the part
    /// does not keep is removed. Returns how many devices.
    pub(crate) fn part_chain_file(&mut self, part: u64, file: &Path, refer: bool) -> Result<usize> {
        let file = folder::tidy(&std::path::absolute(file)?);
        if !file.is_file() {
            bail!("{}: no such chain file", file.display());
        }
        let mut problems = Vec::new();
        let mut used = self.used_ids();
        let devices = folder::read_chain_file(&project_files::DiskFiles, &self.places.home, &file, &mut used, &mut problems)?;
        let count = devices.len();
        self.doc.edit(|p| {
            let t = p.part_mut(part).with_context(|| format!("no part {part}"))?;
            let before: BTreeSet<u64> = t.devices().iter().map(|d| d.id).collect();
            *t.devices_mut()? = devices;
            let ids: BTreeSet<u64> = t.devices().iter().map(|d| d.id).collect();
            for gone in before.difference(&ids) {
                t.drop_lanes_of(*gone);
            }
            t.chain_source = refer.then(|| file.clone());
            t.chain_origin = None;
            Ok(())
        })?;
        self.doc.next_id = self.doc.next_id.max(self.doc.project.max_id() + 1);
        self.doc.warnings.extend(problems);
        self.watch_project_files();
        Ok(count)
    }

    /// Write a part's chain of devices as a chain file: `file` (a
    /// `devices.json`) and a `.state` file beside it for each plugin's state.
    /// Returns the files written.
    pub(crate) fn chain_write(&mut self, part: u64, file: &Path) -> Result<Vec<PathBuf>> {
        self.capture_states();
        let mut t = self.doc.project.part(part).with_context(|| format!("no part {part}"))?.clone();
        self.keep_param_ids(&mut t);
        let dir = crate::session::folder::dir_of(file);
        let (beside, chain) = folder::chain_file_bytes(&t)?;
        let mut written = Vec::new();
        for (name, bytes) in beside {
            let path = dir.join(name);
            self.files_watch.own().write_file(&path, &bytes, false)?;
            written.push(path);
        }
        self.files_watch.own().write_file(file, &chain, false)?;
        written.push(file.to_path_buf());
        Ok(written)
    }
}

/// Where a parameter is in a device's list: by key, else by the device's
/// own id for it, else by its shown name (any case).
fn find_param(params: &[ParamInfo], name: &str) -> Option<usize> {
    params
        .iter()
        .position(|p| p.key == name)
        .or_else(|| params.iter().position(|p| !p.id.is_empty() && p.id == name))
        .or_else(|| params.iter().position(|p| p.name.eq_ignore_ascii_case(name)))
}
