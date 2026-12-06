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
    /// Keep the description of the view `name`, in place of the one it
    /// had. The columns that extensions added to the view go into it again.
    /// Gives the revision of the description.
    fn view_define(_, sh, name: String, description: Data<ViewDescription>) -> Revision {
        sh.views.borrow_mut().define(&name, description.0).map_err(refused)
    }
    /// Add the columns of `extension` to the view `name`. Gives the
    /// revision of the description.
    fn view_extend(_, sh, name: String, extension: Data<ViewExtension>) -> Revision {
        sh.views.borrow_mut().extend(&name, extension.0).map_err(refused)
    }
    /// The description of the view `name` with the columns of its
    /// extensions, and its revision. Nil when the view has none.
    fn view_get(_, sh, name: String) -> Many<(Option<ViewDescription>, Option<Revision>)> {
        let views = sh.views.borrow();
        let found = views.get(&name);
        Ok(Many((found.map(|(description, _)| description.clone()), found.map(|(_, revision)| revision))))
    }
    /// Keep the marks of the layer `layer` of the view `view`, in place of
    /// the marks it had. Gives the revision of the marks.
    fn view_marks_set(_, sh, view: String, layer: String, marks: Data<MarkLayer>) -> Revision {
        Ok(sh.views.borrow_mut().set_marks(&view, &layer, marks.0))
    }
    /// The marks of the layer `layer` of the view `view`, and their
    /// revision. Nil when the layer has none.
    fn view_marks(_, sh, view: String, layer: String) -> Many<(Option<MarkLayer>, Option<Revision>)> {
        let views = sh.views.borrow();
        let found = views.marks(&view, &layer);
        Ok(Many((found.map(|(marks, _)| marks.clone()), found.map(|(_, revision)| revision))))
    }
}
