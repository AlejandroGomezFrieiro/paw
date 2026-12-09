//! The values of the view contract that the kernel keeps: the description
//! of each view and the marks of each layer (`paw.view` in Lua). Each value
//! has a revision, so that a painter can find a change with no compare of
//! the values. Each value has an owner, the extension that gave it, so
//! that the unload of the extension takes its values away. The kernel
//! keeps the values of one Lua state: a reload starts with none.

use std::collections::HashMap;

use paw_scene::description::{ContractError, ViewDescription, ViewExtension};
use paw_scene::marks::MarkLayer;
use thiserror::Error;

/// A number that names one value of the store. A new value gets a number
/// that no value had before.
pub(crate) type Revision = u64;

/// Why the store refuses a value.
#[derive(Debug, Error)]
pub(crate) enum ViewError {
    #[error("no view `{0}`: give its description with paw.view.define first")]
    NoView(String),
    #[error("the view `{0}` has no layer `marks` to draw marks in")]
    NoMarksLayer(String),
    #[error("the view `{view}`: {error}")]
    Contract { view: String, error: ContractError },
}

/// A value and the extension that gave it: `None` for the core and the
/// configuration of the user.
#[derive(Clone)]
struct Owned<T> {
    owner: Option<String>,
    value: T,
}

/// The marks of one layer of a view, by the name of the layer.
struct Layer {
    name: String,
    owner: Option<String>,
    marks: MarkLayer,
    revision: Revision,
}

/// A view: its descriptions, the extensions that came for it, and the
/// layers of its marks.
struct View {
    /// One description for each owner that gave one: the last shows. The
    /// unload of an owner shows the description that its own covered.
    descriptions: Vec<Owned<ViewDescription>>,
    extensions: Vec<Owned<ViewExtension>>,
    /// In the order that they draw: by priority, and in the order that
    /// they came for one priority.
    layers: Vec<Layer>,
    /// The last description with each extension in it: what the painter
    /// draws.
    shown: ViewDescription,
    revision: Revision,
}

impl View {
    /// `description` with each of `extensions` in it.
    fn build(description: &ViewDescription, extensions: &[Owned<ViewExtension>]) -> Result<ViewDescription, ContractError> {
        description.check()?;
        let mut shown = description.clone();
        for extension in extensions {
            shown.extend(&extension.value)?;
        }
        Ok(shown)
    }

    /// Take away the values of `owner`. An extension that no longer fits
    /// the description that shows goes too. Gives whether the view
    /// changed.
    fn unload(&mut self, owner: &str) -> bool {
        let others = |value_owner: &Option<String>| value_owner.as_deref() != Some(owner);
        let counts = (self.descriptions.len(), self.extensions.len(), self.layers.len());
        self.descriptions.retain(|description| others(&description.owner));
        self.extensions.retain(|extension| others(&extension.owner));
        self.layers.retain(|layer| others(&layer.owner));
        if counts == (self.descriptions.len(), self.extensions.len(), self.layers.len()) {
            return false;
        }
        if let Some(description) = self.descriptions.last() {
            let mut shown = description.value.clone();
            self.extensions.retain(|extension| shown.extend(&extension.value).is_ok());
            self.shown = shown;
        }
        true
    }
}

/// The descriptions and the marks that Lua gave.
#[derive(Default)]
pub(crate) struct Views {
    views: HashMap<String, View>,
    last: Revision,
}

impl Views {
    fn next(&mut self) -> Revision {
        self.last += 1;
        self.last
    }

    fn view(&self, name: &str) -> Result<&View, ViewError> {
        self.views.get(name).ok_or_else(|| ViewError::NoView(name.to_string()))
    }

    /// Keep the description of the view `name` from `owner`, in place of
    /// the one that `owner` gave before. The extensions that the view had
    /// go into it again. The view does not change when one of them does
    /// not fit.
    pub(crate) fn define(&mut self, name: &str, owner: Option<String>, description: ViewDescription) -> Result<Revision, ViewError> {
        let contract = |error| ViewError::Contract { view: name.to_string(), error };
        let old = self.views.get(name);
        let shown = View::build(&description, old.map_or(&[][..], |view| &view.extensions)).map_err(contract)?;
        let mut descriptions: Vec<_> = old.map_or_else(Vec::new, |view| view.descriptions.iter().filter(|old| old.owner != owner).cloned().collect());
        descriptions.push(Owned { owner, value: description });
        let revision = self.next();
        match self.views.get_mut(name) {
            Some(view) => (view.descriptions, view.shown, view.revision) = (descriptions, shown, revision),
            None => {
                let view = View { descriptions, extensions: Vec::new(), layers: Vec::new(), shown, revision };
                self.views.insert(name.to_string(), view);
            }
        }
        Ok(revision)
    }

    /// Add the columns of `extension` from `owner` to the view `name`, and
    /// keep the extension for a later description of the view.
    pub(crate) fn extend(&mut self, name: &str, owner: Option<String>, extension: ViewExtension) -> Result<Revision, ViewError> {
        let mut shown = self.view(name)?.shown.clone();
        shown.extend(&extension).map_err(|error| ViewError::Contract { view: name.to_string(), error })?;
        let revision = self.next();
        let view = self.views.get_mut(name).expect("the view is there");
        view.extensions.push(Owned { owner, value: extension });
        (view.shown, view.revision) = (shown, revision);
        Ok(revision)
    }

    /// The description of the view `name` with its extensions, and its
    /// revision.
    pub(crate) fn get(&self, name: &str) -> Option<(&ViewDescription, Revision)> {
        self.views.get(name).map(|view| (&view.shown, view.revision))
    }

    /// Take the view `name` away, with its extensions and its marks. Gives
    /// whether it was there.
    pub(crate) fn remove(&mut self, name: &str) -> bool {
        self.views.remove(name).is_some()
    }

    /// Take away each value that `owner` gave: its descriptions, its
    /// extensions and the layers of its marks. A view goes when none of
    /// its descriptions stays. Gives how many views changed.
    pub(crate) fn unload(&mut self, owner: &str) -> usize {
        let mut changed = 0;
        let mut revision = self.last;
        self.views.retain(|_, view| {
            if view.unload(owner) {
                changed += 1;
                revision += 1;
                view.revision = revision;
            }
            !view.descriptions.is_empty()
        });
        self.last = revision;
        changed
    }

    /// Keep the marks of the layer `layer` of the view `view` from
    /// `owner`, in place of the marks that it had. The view needs the
    /// layer `marks` in its description.
    pub(crate) fn set_marks(&mut self, view: &str, layer: &str, owner: Option<String>, marks: MarkLayer) -> Result<Revision, ViewError> {
        if !self.view(view)?.shown.has_layer("marks") {
            return Err(ViewError::NoMarksLayer(view.to_string()));
        }
        let revision = self.next();
        let layers = &mut self.views.get_mut(view).expect("the view is there").layers;
        layers.retain(|old| old.name != layer);
        let at = layers.partition_point(|other| other.marks.priority <= marks.priority);
        layers.insert(at, Layer { name: layer.to_string(), owner, marks, revision });
        Ok(revision)
    }

    /// Take the marks of the layer `layer` of the view `view` away. Gives
    /// whether the layer was there.
    pub(crate) fn remove_marks(&mut self, view: &str, layer: &str) -> bool {
        let Some(view) = self.views.get_mut(view) else { return false };
        let count = view.layers.len();
        view.layers.retain(|old| old.name != layer);
        view.layers.len() < count
    }

    /// The marks of each layer of the view `view`, in the order that they
    /// draw.
    pub(crate) fn mark_layers(&self, view: &str) -> impl Iterator<Item = &MarkLayer> {
        self.views.get(view).into_iter().flat_map(|view| view.layers.iter().map(|layer| &layer.marks))
    }

    /// The marks of one layer of a view, and their revision.
    pub(crate) fn marks(&self, view: &str, layer: &str) -> Option<(&MarkLayer, Revision)> {
        let found = self.views.get(view)?.layers.iter().find(|old| old.name == layer)?;
        Some((&found.marks, found.revision))
    }
}

#[cfg(test)]
mod tests {
    use paw_scene::description::{Align, Column, ColumnInsert, Content, Place, Rows, Size};

    use super::*;

    fn field(name: &str) -> Column {
        Column { name: None, content: Content::Field { field: name.into(), format: None }, size: Size::Fit, align: Align::Left }
    }

    fn description(columns: &[&str]) -> ViewDescription {
        ViewDescription { rows: Rows::Parts, columns: columns.iter().map(|name| field(name)).collect(), layers: vec!["marks".into()], status: Vec::new(), glyphs: Default::default(), hues: Vec::new(), ascii: false, wave_scale: Default::default(), bands: Vec::new() }
    }

    fn after(name: &str, anchor: &str) -> ViewExtension {
        ViewExtension { columns: vec![ColumnInsert { column: field(name), place: Place::After(anchor.into()) }] }
    }

    fn columns(views: &Views, view: &str) -> Vec<String> {
        views.get(view).map(|(shown, _)| shown.columns.iter().map(|column| column.name().to_string()).collect()).unwrap_or_default()
    }

    fn layer(priority: i32) -> MarkLayer {
        MarkLayer { priority, marks: Vec::new() }
    }

    fn owner(name: &str) -> Option<String> {
        Some(name.into())
    }

    #[test]
    fn the_unload_of_an_extension_takes_its_values_and_shows_the_description_it_covered() {
        let mut views = Views::default();
        views.define("arrange", None, description(&["name"])).unwrap();
        views.define("arrange", owner("wide"), description(&["index", "name"])).unwrap();
        views.extend("arrange", owner("lyrics"), after("lyrics", "name")).unwrap();
        views.extend("arrange", owner("pan"), after("pan", "index")).unwrap();
        views.define("own", owner("lyrics"), description(&["word"])).unwrap();
        views.set_marks("arrange", "lint", owner("lyrics"), layer(10)).unwrap();
        views.set_marks("arrange", "spell", None, layer(20)).unwrap();
        assert_eq!(columns(&views, "arrange"), ["index", "pan", "name", "lyrics"]);
        let before = views.get("arrange").unwrap().1;

        assert_eq!(views.unload("lyrics"), 2, "the views that changed");
        assert_eq!(columns(&views, "arrange"), ["index", "pan", "name"]);
        assert!(views.get("arrange").unwrap().1 > before, "a new revision");
        assert!(views.marks("arrange", "lint").is_none() && views.marks("arrange", "spell").is_some(), "only its layer goes");
        assert!(views.get("own").is_none(), "its own view goes");

        assert_eq!(views.unload("wide"), 1);
        assert_eq!(columns(&views, "arrange"), ["name"], "the core's description, and the extension that fits no more goes");
        views.define("arrange", owner("wide"), description(&["index", "name"])).unwrap();
        assert_eq!(columns(&views, "arrange"), ["index", "name"]);
    }

    #[test]
    fn the_layers_of_a_view_are_in_the_order_of_their_priority() {
        let mut views = Views::default();
        views.define("arrange", None, description(&["name"])).unwrap();
        for (name, priority) in [("c", 30), ("a", 10), ("b", 30), ("d", 20)] {
            views.set_marks("arrange", name, None, layer(priority)).unwrap();
        }
        views.set_marks("arrange", "a", None, layer(40)).unwrap();
        let order: Vec<&str> = views.views["arrange"].layers.iter().map(|layer| layer.name.as_str()).collect();
        assert_eq!(order, ["d", "c", "b", "a"]);
        assert!(views.remove_marks("arrange", "c"));
        assert!(!views.remove_marks("arrange", "c"), "a layer that is not there");
    }

    #[test]
    fn marks_need_a_view_with_the_layer_marks() {
        let mut views = Views::default();
        assert!(matches!(views.set_marks("arrange", "lint", None, layer(0)), Err(ViewError::NoView(_))));
        let mut plain = description(&["name"]);
        plain.layers.clear();
        views.define("arrange", None, plain).unwrap();
        assert!(matches!(views.set_marks("arrange", "lint", None, layer(0)), Err(ViewError::NoMarksLayer(_))));
    }
}
