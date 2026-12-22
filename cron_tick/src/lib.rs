#![cfg_attr(docsrs, feature(doc_cfg))]

//! Pure-Rust 5-field and 6-field Gregorian cron expression parser and next-fire calculator.

mod error;
mod expr;

pub use error::{Error, Result};
pub use expr::CronExpr;
