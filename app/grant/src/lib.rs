//! The flows a grant signs in with, as a bundle declares them and as sans-I/O machines: the
//! authorization code with PKCE ([`AuthCode`]) and the JWT bearer ([`JwtBearer`]), the parts a
//! consent asks for ([`Parts`]), and the tokens they give. The host that performs them is
//! `suzatary-plugin`'s.

#![forbid(unsafe_code)]

mod auth_code;
mod callback;
mod client;
mod flow;
mod jwt_bearer;
mod parts;
mod pkce;
mod tokens;

pub use auth_code::{AuthCode, Exchanged};
pub use callback::{Callback, Code};
pub use client::{Client, ClientId, ClientSecret};
pub use flow::{Flow, RawFlow};
pub use jwt_bearer::{Claims, JwtBearer, ServiceKey};
pub use parts::{PartDef, Parts, UnknownPart};
pub use pkce::{Challenge, State, Verifier};
pub use tokens::{AccessToken, KeptGrant, RefreshToken, Refreshed};
