//! A program as a host page drives it: flags and inputs as JSON, events by id, patches as bytes,
//! effects as JSON. The host names each ask by a [`Handle`] and never reads one. [`export_element!`](crate::export_element) makes it a wasm-bindgen class,
//! and [`export_application!`](crate::export_application) one that also hears the address.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::application::{Application, Requested};
use crate::asks::{Asks, Handle, Kinded};
use crate::node::On;
use crate::program::{Frame, Program, Runtime};
use crate::subpatch::SubPatch;

/// The host holds each ask a program wrote, by the program's own `Slot`, and the program gets back
/// the ask a handle names. An ask is the program's: an effect's asks, a source's slot.
pub trait Hosted: Program<Flags: DeserializeOwned, Slot: Kinded, Sub: Serialize> {
    /// An effect as the host reads it, each ask as a handle.
    type Told: Serialize;
    /// `ask` gives each ask of the effect a handle, once.
    fn told(effect: Self::Effect, ask: impl FnMut(Self::Slot) -> Handle) -> Self::Told;

    /// An input as the host prints it, each ask as a handle.
    type Input: DeserializeOwned;
    /// `ask` gives the ask its handle names, and none for a handle that names no ask of this case;
    /// the input then steps nothing.
    fn input(
        input: Self::Input,
        ask: impl FnOnce(Handle) -> Option<Self::Slot>,
    ) -> Option<Self::Msg>;
    /// An input whose answer the host hands over beside it as text, in UTF-8: the program parses
    /// that text once, into the type that reads it, and no answer is printed inside an input's JSON.
    type Reply: DeserializeOwned;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Self::Slot>,
    ) -> Option<Self::Msg>;

    /// `{"flags": …, "inputs": […]}` that a worker hands the page's class on the same module
    /// (`web/src/pages/rehearse.ts`), so the code a page's first readings run, its class's
    /// exports included, is compiled before the page needs it.
    #[must_use]
    fn rehearsal() -> Option<&'static str> {
        None
    }
}

pub struct Host<P: Hosted> {
    runtime: Runtime<P>,
    asks: Asks<P::Slot>,
    effects: Vec<P::Told>,
    subs: Vec<SubPatch<Handle, P::Sub>>,
}

impl<P: Hosted> Host<P> {
    pub fn start(flags: &str) -> Result<(Self, Vec<u8>), String> {
        let flags = serde_json::from_str::<serde_json::Value>(flags)
            .and_then(serde_json::from_value)
            .map_err(|e| format!("flags: {e}"))?;
        let (runtime, frame) = Runtime::start(flags);
        let mut host = Self {
            runtime,
            asks: Asks::default(),
            effects: Vec::new(),
            subs: Vec::new(),
        };
        let patches = host.took(frame);
        Ok((host, patches))
    }

    /// A bad input steps nothing, and neither does one that names an ask this host holds no more:
    /// that is `None`, as an event no handler took.
    pub fn input(&mut self, input: &str) -> Result<Option<Vec<u8>>, String> {
        let input = serde_json::from_str::<serde_json::Value>(input)
            .and_then(serde_json::from_value)
            .map_err(|e| format!("input: {e}"))?;
        let msg = P::input(input, |handle| self.asks.resolve(handle));
        Ok(msg.map(|msg| self.sent(msg)))
    }

    /// As [`Host::input`]; the reply's text is the program's to parse.
    pub fn reply(&mut self, reply: &str, text: Vec<u8>) -> Result<Option<Vec<u8>>, String> {
        let reply = serde_json::from_str::<serde_json::Value>(reply)
            .and_then(serde_json::from_value)
            .map_err(|e| format!("reply: {e}"))?;
        let msg = P::reply(reply, text, |handle| self.asks.resolve(handle));
        Ok(msg.map(|msg| self.sent(msg)))
    }

    /// `None` when no handler took it, so the painter leaves it to the browser.
    pub fn event(&mut self, id: u32, on: u8, words: String) -> Option<Vec<u8>> {
        let frame = self.runtime.event(id, On::of(on)?, words)?;
        Some(self.took(frame))
    }

    #[must_use]
    pub fn fresh(&self) -> Vec<u8> {
        self.runtime.fresh()
    }

    /// The effects since the host last took them, as a JSON array.
    pub fn effects(&mut self) -> Result<String, String> {
        serde_json::to_string(&std::mem::take(&mut self.effects))
            .map_err(|e| format!("effects: {e}"))
    }

    /// The changes to the listeners since the host last took them, as a JSON array, to be applied before the effects.
    pub fn subs(&mut self) -> Result<String, String> {
        serde_json::to_string(&std::mem::take(&mut self.subs)).map_err(|e| format!("subs: {e}"))
    }

    /// The name of the ask `handle` stands for, for a log line; none if it stands for nothing.
    #[must_use]
    pub fn asked(&self, handle: Handle) -> Option<&'static str> {
        self.asks.kind(handle)
    }

    /// The host will not answer the effect that carries `handle`.
    pub fn let_go(&mut self, handle: Handle) {
        self.asks.let_go(handle);
    }

    /// How many handles stand for an ask now.
    #[must_use]
    pub fn held(&self) -> usize {
        self.asks.live()
    }

    fn sent(&mut self, msg: P::Msg) -> Vec<u8> {
        let frame = self.runtime.send(msg);
        self.took(frame)
    }

    /// The frame's listeners and effects as the host reads them, which names each ask by a handle.
    fn took(&mut self, frame: Frame<P::Effect, P::Slot, P::Sub>) -> Vec<u8> {
        let asks = &mut self.asks;
        self.subs
            .extend(frame.subs.into_iter().filter_map(|patch| match patch {
                SubPatch::Start { slot, source } => Some(SubPatch::Start {
                    slot: asks.subscribe(slot),
                    source,
                }),
                SubPatch::Stop { slot } => asks.stop(&slot).map(|slot| SubPatch::Stop { slot }),
            }));
        self.effects.extend(
            frame
                .effects
                .into_iter()
                .map(|effect| P::told(effect, |ask| asks.once(ask))),
        );
        frame.patches
    }
}

impl<P: Hosted + Application<Url: DeserializeOwned, Origin: DeserializeOwned>> Host<P> {
    /// The address moved, by any cause; a bad address steps nothing.
    pub fn changed(&mut self, url: &str) -> Result<Vec<u8>, String> {
        let url = serde_json::from_str(url).map_err(|e| format!("url: {e}"))?;
        Ok(self.sent(P::url_changed(url)))
    }

    /// A link followed or an open asked; a bad request steps nothing.
    pub fn requested(&mut self, request: &str) -> Result<Vec<u8>, String> {
        let request: Requested<P::Url, P::Origin> =
            serde_json::from_str(request).map_err(|e| format!("request: {e}"))?;
        Ok(self.sent(P::url_requested(request)))
    }
}

/// The class of [`export_element!`](crate::export_element) over the application `$program`,
/// with `changed(url)` and `requested(json)`.
#[macro_export]
macro_rules! export_application {
    ($class:ident = $program:ty) => {
        $crate::export_element!($class = $program);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            /// JSON of the application's `Url`.
            pub fn changed(&mut self, url: &str) -> Result<Vec<u8>, wasm_bindgen::JsError> {
                self.host
                    .changed(url)
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            /// JSON of a `Requested`.
            pub fn requested(&mut self, request: &str) -> Result<Vec<u8>, wasm_bindgen::JsError> {
                self.host
                    .requested(request)
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }
        }
    };
}

/// A wasm-bindgen class `$class` over the element `$program`: `new(flags)`, `first()` (the first
/// paint), `input(json)`, `reply(json, text)`, `event(id, on, words)`, `fresh()`, `effects()`,
/// `subs()`, `asked(handle)`, `let_go(handle)`, and the static `rehearsal()`. Needs `wasm-bindgen`.
#[macro_export]
macro_rules! export_element {
    ($class:ident = $program:ty) => {
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub struct $class {
            host: $crate::host::Host<$program>,
            first: Vec<u8>,
        }

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $class {
            #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
            pub fn new(flags: &str) -> Result<$class, wasm_bindgen::JsError> {
                let (host, first) =
                    $crate::host::Host::start(flags).map_err(|e| wasm_bindgen::JsError::new(&e))?;
                Ok($class { host, first })
            }

            pub fn first(&mut self) -> Vec<u8> {
                std::mem::take(&mut self.first)
            }

            /// `undefined` when the input names an ask the page no longer holds.
            pub fn input(&mut self, input: &str) -> Result<Option<Vec<u8>>, wasm_bindgen::JsError> {
                self.host
                    .input(input)
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            pub fn reply(
                &mut self,
                reply: &str,
                text: Vec<u8>,
            ) -> Result<Option<Vec<u8>>, wasm_bindgen::JsError> {
                self.host
                    .reply(reply, text)
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            pub fn event(&mut self, id: u32, on: u8, words: String) -> Option<Vec<u8>> {
                self.host.event(id, on, words)
            }

            pub fn fresh(&self) -> Vec<u8> {
                self.host.fresh()
            }

            pub fn effects(&mut self) -> Result<String, wasm_bindgen::JsError> {
                self.host
                    .effects()
                    .map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            pub fn subs(&mut self) -> Result<String, wasm_bindgen::JsError> {
                self.host.subs().map_err(|e| wasm_bindgen::JsError::new(&e))
            }

            /// The name of the ask `handle` stands for, `undefined` if it stands for none.
            pub fn asked(&self, handle: u32) -> Option<String> {
                self.host
                    .asked($crate::asks::Handle(handle))
                    .map(str::to_owned)
            }

            /// The host will not answer the effect that carries `handle`.
            pub fn let_go(&mut self, handle: u32) {
                self.host.let_go($crate::asks::Handle(handle));
            }

            pub fn rehearsal() -> Option<String> {
                <$program as $crate::host::Hosted>::rehearsal().map(str::to_owned)
            }
        }
    };
}
