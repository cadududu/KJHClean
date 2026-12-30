//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod calc;
pub mod codes;
pub mod config;
pub mod convert;
pub mod date;
pub mod dongles;
pub mod downloads;
pub mod dress;
pub mod edit;
pub mod family;
pub mod feeds;
pub mod gadgets;
pub mod heat;
pub mod hidpp;
pub mod hub;
pub mod i18n;
pub mod ics;
pub mod imap;
pub mod keys;
pub mod layout;
pub mod load;
pub mod lyrics;
pub mod mail;
pub mod quickadd;
pub mod removal;
pub mod safe;
pub mod search;
pub mod smtp;
pub mod start;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod teamspeak;
pub mod themes;
pub mod toast;
pub mod usage;
pub mod voice;
pub mod widgets;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "KJH Clean";
