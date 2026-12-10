//! A `sink`: `render` of one object in a fresh instance.

use std::sync::Arc;

use suzatary_health::health::plugin::Said;
use suzatary_services::plugin::{Allowed, Rendered, Verb};

use crate::call::{Call, Mail, sink_v0_7, sink_v0_8};
use crate::contract::Contract;
use crate::host::{Fresh, in_time, stopped};
use crate::prepared::Unperformed;
use crate::{Budget, Effects, Object, Prepared, Run, RunError};

/// A `sink` component, loaded.
pub struct Sink {
    allowed: Arc<Allowed>,
    pre: Pre,
    budget: Budget,
}

/// The component prepared at the contract version it was built against.
pub(crate) enum Pre {
    V0_7(sink_v0_7::SinkPre<Call>),
    V0_8(sink_v0_8::SinkPre<Call>),
}

impl Sink {
    pub(crate) fn new(allowed: Allowed, pre: Pre, budget: Budget) -> Self {
        Self {
            allowed: Arc::new(allowed),
            pre,
            budget,
        }
    }

    /// The version of the contract it is linked at.
    #[must_use]
    pub fn contract(&self) -> &'static str {
        match self.pre {
            Pre::V0_7(_) => Contract::V0_7,
            Pre::V0_8(_) => Contract::V0_8,
        }
        .version()
    }

    /// The requests the plugin renders for `object`, unchecked, in a fresh store under the host's
    /// [`Budget`]. The plugin has no import, so `effects` is read only for the wall clock.
    #[must_use]
    pub(crate) fn render(&self, effects: &Effects, object: &Object) -> Run<Vec<Rendered>> {
        let engine = match &self.pre {
            Pre::V0_7(pre) => pre.engine(),
            Pre::V0_8(pre) => pre.engine(),
        };
        let mut call = Fresh::new(engine, &self.allowed, effects, self.budget, Mail::Closed);
        let result = self.call(&mut call.store, object);
        call.end(result).0
    }

    fn call(
        &self,
        store: &mut wasmtime::Store<Call>,
        object: &Object,
    ) -> Result<Vec<Rendered>, RunError> {
        match &self.pre {
            Pre::V0_7(pre) => at_v0_7::render(pre, store, object),
            Pre::V0_8(pre) => at_v0_8::render(pre, store, object),
        }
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

/// `render` at one contract version, written once and expanded for each: the generated types
/// differ by version.
macro_rules! wire {
    ($bindings:ident) => {
        use $bindings::exports::suzatary::plugin::render::{Method, Request};

        pub(super) fn render(
            pre: &$bindings::SinkPre<Call>,
            store: &mut wasmtime::Store<Call>,
            object: &Object,
        ) -> Result<Vec<Rendered>, RunError> {
            let instance = pre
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
    };
}

mod at_v0_7 {
    use super::{Call, Object, Rendered, RunError, Said, Verb, in_time, sink_v0_7, stopped};

    wire!(sink_v0_7);
}

mod at_v0_8 {
    use super::{Call, Object, Rendered, RunError, Said, Verb, in_time, sink_v0_8, stopped};

    wire!(sink_v0_8);
}
