//! Thumbnail extraction, background generation and an in-memory cache.

mod extract;
mod worker;

pub use extract::{
    CATALOG_THUMBNAIL_EDGE, CATALOG_THUMBNAIL_QUALITY, ThumbError, catalog_thumbnail,
    choose_preview, choose_scale, orient, thumbnail,
};
pub use rawstride_libjpeg::{Decoder, Encoder, Rgb8, Scale};
pub use worker::{ThumbSource, ThumbWorker, ThumbnailEvent, ThumbnailRequest};
