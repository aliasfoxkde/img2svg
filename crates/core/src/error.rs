#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("No visible image pixels were found.")]
    EmptyImage,
    #[error("The image could not be decoded: {0}")]
    Decode(String),
    #[error("The image dimensions are invalid.")]
    InvalidDimensions,
    #[error("Tracing failed: {0}")]
    Trace(String),
    #[error("Invalid SVG path data: {0}")]
    Path(String),
    #[error("The SVG could not be rendered: {0}")]
    Svg(String),
    #[error("That scale would exceed the 64 megapixel export limit. Choose a smaller scale or lower trace resolution.")]
    ExportTooLarge,
    #[error("Unsupported export format: {0}")]
    UnsupportedFormat(String),
    #[error("The image could not be encoded: {0}")]
    Encode(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
