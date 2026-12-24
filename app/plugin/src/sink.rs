//! A `sink`: `render` of one object in a fresh instance.

use suzatary_services::plugin::{Rendered, Verb};

use crate::call::{Call, Mail, sink};
use sink::exports::suzatary::plugin::render::{Method, Request};

use crate::loaded::Loaded;
use crate::prepared::Unperformed;
use crate::{Effects, Object, Prepared, Run, RunError};

/// A `sink` component, loaded.
pub struct Sink(Loaded<sink::SinkPre<Call>>);

impl Sink {
    pub(crate) fn new(loaded: Loaded<sink::SinkPre<Call>>) -> Self {
        Self(loaded)
    }

    /// The requests the plugin renders for `object`, unchecked, in a fresh store under the host's
    /// [`Budget`](crate::Budget). The plugin has no import, so `effects` is read only for the wall
    /// clock.
    #[must_use]
    pub(crate) fn render(&self, effects: &Effects, object: &Object) -> Run<Vec<Rendered>> {
        let (run, _) = self.0.call(
            effects,
            Mail::Closed,
            |pre, store| pre.instantiate(store),
            |instance, store| {
                (instance.suzatary_plugin_render()).call_render(store, object.bytes())
            },
        );
        run.map(|requests| requests.into_iter().map(rendered).collect())
    }

    /// Render `object` and admit every request.
    ///
    /// # Errors
    /// [`Unperformed::Render`] when the plugin does not answer, [`Unperformed::Refused`] for the
    /// first request the manifest does not allow.
    pub fn prepare(&self, effects: &Effects, object: &Object) -> Result<Prepared, Unperformed> {
        self.admit(object, self.render(effects, object).result)
    }

    /// Admit the requests a render of `object` answered, as [`Sink::prepare`] does.
    ///
    /// # Errors
    /// The same as [`Sink::prepare`].
    pub(crate) fn admit(
        &self,
        object: &Object,
        rendered: Result<Vec<Rendered>, RunError>,
    ) -> Result<Prepared, Unperformed> {
        let rendered = rendered.map_err(Unperformed::Render)?;
        Prepared::of(self.0.allowed(), object, rendered, self.0.budget().time)
    }
}

/// One request the plugin renders, as the host reads it.
fn rendered(request: Request) -> Rendered {
    Rendered {
        verb: match request.method {
            Method::Post => Verb::Post,
            Method::Put => Verb::Put,
        },
        url: request.url,
        headers: request
            .headers
            .into_iter()
            .map(|header| (header.name, header.value))
            .collect(),
        body: request.body,
        grant: request.grant,
    }
}
