//! `paw.api`: the descriptions of views and the marks of their layers, as
//! `paw.view` gives them (`crate::views`).

use paw_scene::description::{ViewDescription, ViewExtension};
use paw_scene::marks::MarkLayer;

use crate::views::{Revision, ViewError};

use super::typed::{Data, Many};

fn refused(error: ViewError) -> mlua::Error {
    mlua::Error::runtime(error.to_string())
}

functions! {
    /// Keep the description of the view `name` from `owner` (nil for the
    /// core and the user), in place of the one that `owner` gave before.
    /// The columns that extensions added to the view go into it again.
    /// Gives the revision of the description.
    fn view_define(_, sh, name: String, description: Data<ViewDescription>, owner: Option<String>) -> Revision {
        sh.views.borrow_mut().define(&name, owner, description.0).map_err(refused)
    }
    /// Add the columns of `extension` from `owner` to the view `name`.
    /// Gives the revision of the description.
    fn view_extend(_, sh, name: String, extension: Data<ViewExtension>, owner: Option<String>) -> Revision {
        sh.views.borrow_mut().extend(&name, owner, extension.0).map_err(refused)
    }
    /// The description of the view `name` with the columns of its
    /// extensions, and its revision. Nil when the view has none.
    fn view_get(_, sh, name: String) -> Many<(Option<ViewDescription>, Option<Revision>)> {
        let views = sh.views.borrow();
        let found = views.get(&name);
        Ok(Many((found.map(|(description, _)| description.clone()), found.map(|(_, revision)| revision))))
    }
    /// Take the view `name` away, with its extensions and its marks. Gives
    /// whether it was there.
    fn view_remove(_, sh, name: String) -> bool {
        Ok(sh.views.borrow_mut().remove(&name))
    }
    /// Take away the descriptions, the extensions and the marks that the
    /// extension `owner` gave, at its unload. Gives how many views changed.
    fn view_unload(_, sh, owner: String) -> usize {
        Ok(sh.views.borrow_mut().unload(&owner))
    }
    /// Keep the marks of the layer `layer` of the view `view` from `owner`,
    /// in place of the marks it had. Gives the revision of the marks.
    fn view_marks_set(_, sh, view: String, layer: String, marks: Data<MarkLayer>, owner: Option<String>) -> Revision {
        sh.views.borrow_mut().set_marks(&view, &layer, owner, marks.0).map_err(refused)
    }
    /// Take the marks of the layer `layer` of the view `view` away. Gives
    /// whether the layer had marks.
    fn view_marks_remove(_, sh, view: String, layer: String) -> bool {
        Ok(sh.views.borrow_mut().remove_marks(&view, &layer))
    }
    /// The marks of each layer of the view `view`, in the order that they
    /// draw: by priority, and in the order that they came for one priority.
    fn view_mark_layers(_, sh, view: String) -> Vec<MarkLayer> {
        Ok(sh.views.borrow().mark_layers(&view).cloned().collect())
    }
    /// The marks of the layer `layer` of the view `view`, and their
    /// revision. Nil when the layer has none.
    fn view_marks(_, sh, view: String, layer: String) -> Many<(Option<MarkLayer>, Option<Revision>)> {
        let views = sh.views.borrow();
        let found = views.marks(&view, &layer);
        Ok(Many((found.map(|(marks, _)| marks.clone()), found.map(|(_, revision)| revision))))
    }
}
