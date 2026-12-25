//! Crawling code a tile may choose to use: the fetch of one address and the
//! reader of `robots.txt` (ADR 0028). What to ask for, the pause between
//! requests and what a redirect means are the tile's own.

pub mod fetch;
pub mod robots;
