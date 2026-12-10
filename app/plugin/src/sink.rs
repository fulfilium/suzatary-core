//! A `sink`: `render` of one object in a fresh instance.

use std::sync::Arc;

use suzatary_health::health::plugin::Said;
use suzatary_services::plugin::{Allowed, Rendered, Verb};

use crate::call::{Call, Mail, sink_v0_7};
use crate::host::{Fresh, in_time, stopped};
use crate::prepared::Unperformed;
use crate::{Budget, Effects, Object, Prepared, Run, RunError};

/// A `sink` component, loaded.
pub struct Sink {
    allowed: Arc<Allowed>,
    pre: sink_v0_7::SinkPre<Call>,
    budget: Budget,
}

impl Sink {
    pub(crate) fn new(allowed: Allowed, pre: sink_v0_7::SinkPre<Call>, budget: Budget) -> Self {
        Self {
            allowed: Arc::new(allowed),
            pre,
            budget,
        }
    }

    /// The requests the plugin renders for `object`, unchecked, in a fresh store under the host's
    /// [`Budget`]. The plugin has no import, so `effects` is read only for the wall clock.
    #[must_use]
    pub(crate) fn render(&self, effects: &Effects, object: &Object) -> Run<Vec<Rendered>> {
        let mut call = Fresh::new(
            self.pre.engine(),
            &self.allowed,
            effects,
            self.budget,
            Mail::Closed,
        );
        let result = self.call(&mut call.store, object);
        call.end(result).0
    }

    fn call(
        &self,
        store: &mut wasmtime::Store<Call>,
        object: &Object,
    ) -> Result<Vec<Rendered>, RunError> {
        let instance = self
            .pre
            .instantiate(&mut *store)
            .map_err(|e| stopped(store, &e, RunError::Instantiate))?;
        let answer = instance
            .suzatary_plugin_render()
            .call_render(&mut *store, object.bytes())
            .map_err(|e| stopped(store, &e, RunError::Trapped))?;
        in_time(store)?;
        answer
            .map(|requests| requests.into_iter().map(rendered).collect())
            .map_err(|said| RunError::Plugin(Said::clip(said)))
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
        Prepared::of(&self.allowed, object, rendered, self.budget.time)
    }
}

fn rendered(request: sink_v0_7::exports::suzatary::plugin::render::Request) -> Rendered {
    use sink_v0_7::exports::suzatary::plugin::render::Method;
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
