//! The values of the view contract that the kernel keeps: the description
//! of each view and the marks of each layer (`paw.view` in Lua). Each value
//! has a revision, so that a painter can find a change with no compare of
//! the values. The kernel keeps the values of one Lua state: a reload
//! starts with none.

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
    #[error("the view `{view}`: {error}")]
    Contract { view: String, error: ContractError },
}

/// A view and the extensions that came for it, in their order.
struct Defined {
    extensions: Vec<ViewExtension>,
    /// The description of `paw.view.define` with each extension in it:
    /// what the painter draws.
    shown: ViewDescription,
    revision: Revision,
}

/// The descriptions and the marks that Lua gave.
#[derive(Default)]
pub(crate) struct Views {
    views: HashMap<String, Defined>,
    marks: HashMap<(String, String), (MarkLayer, Revision)>,
    last: Revision,
}

impl Views {
    fn next(&mut self) -> Revision {
        self.last += 1;
        self.last
    }

    /// Keep the description of the view `name`. The extensions that the
    /// view had before go into the new description again. The view does
    /// not change when one of them does not fit.
    pub(crate) fn define(&mut self, name: &str, description: ViewDescription) -> Result<Revision, ViewError> {
        let fail = |error| ViewError::Contract { view: name.to_string(), error };
        description.check().map_err(fail)?;
        let extensions = self.views.get(name).map(|old| old.extensions.clone()).unwrap_or_default();
        let mut shown = description;
        for extension in &extensions {
            shown.extend(extension).map_err(fail)?;
        }
        let revision = self.next();
        self.views.insert(name.to_string(), Defined { extensions, shown, revision });
        Ok(revision)
    }

    /// Add the columns of `extension` to the view `name`, and keep the
    /// extension for a later description of the view.
    pub(crate) fn extend(&mut self, name: &str, extension: ViewExtension) -> Result<Revision, ViewError> {
        let defined = self.views.get_mut(name).ok_or_else(|| ViewError::NoView(name.to_string()))?;
        defined.shown.extend(&extension).map_err(|error| ViewError::Contract { view: name.to_string(), error })?;
        defined.extensions.push(extension);
        self.last += 1;
        defined.revision = self.last;
        Ok(self.last)
    }

    /// The description of the view `name` with its extensions, and its
    /// revision.
    pub(crate) fn get(&self, name: &str) -> Option<(&ViewDescription, Revision)> {
        self.views.get(name).map(|defined| (&defined.shown, defined.revision))
    }

    /// Keep the marks of the layer `layer` of the view `view`, in place of
    /// the marks that it had.
    pub(crate) fn set_marks(&mut self, view: &str, layer: &str, marks: MarkLayer) -> Revision {
        let revision = self.next();
        self.marks.insert((view.to_string(), layer.to_string()), (marks, revision));
        revision
    }

    /// The marks of one layer of a view, and their revision.
    pub(crate) fn marks(&self, view: &str, layer: &str) -> Option<(&MarkLayer, Revision)> {
        self.marks.get(&(view.to_string(), layer.to_string())).map(|(marks, revision)| (marks, *revision))
    }
}
