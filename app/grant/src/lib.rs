//! The flows a grant signs in with, as a bundle declares them and as sans-I/O machines: the
//! authorization code with PKCE ([`AuthCode`]), the device code ([`DeviceCode`]) and the JWT bearer ([`JwtBearer`]), the parts a
//! consent asks for ([`Parts`]), and the tokens they give. The host that performs them is
//! `suzatary-plugin`'s.

#![forbid(unsafe_code)]

mod auth_code;
mod callback;
mod client;
mod declared;
mod device_code;
mod flow;
mod jwt_bearer;
mod parts;
mod pkce;
mod redirect;
mod tokens;

pub use auth_code::{AuthCode, Exchanged};
pub use callback::{Callback, Code};
pub use client::{Client, ClientId, ClientSecret};
pub use device_code::DeviceCode;
pub use flow::{Flow, RawFlow};
pub use jwt_bearer::{Claims, JwtBearer, ServiceKey};
pub use parts::{Needs, PartDef, Parts, UnknownPart};
pub use pkce::{Challenge, State, Verifier};
pub use redirect::{CALLBACK, CONSENT, Redirect};
pub use tokens::{AccessToken, KeptGrant, RefreshToken, Refreshed};
