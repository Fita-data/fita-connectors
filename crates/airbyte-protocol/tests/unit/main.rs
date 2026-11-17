//! Unit tests of airbyte-protocol, through its public API. One module per source module;
//! `support` holds the fake sources and helpers they share.

mod error;
mod message;
mod runner;
mod source;
mod stream_states;
mod support;
mod writer;
