use img2svg_core::settings::Tracer;
use img2svg_core::{vectorize_bytes, GradientMode, Settings};

const SOURCE: &[u8] = include_bytes!("fixtures/layered-gradients.png");
const JPEG_GRADIENT: &[u8] = include_bytes!("../../web/samples/gradients/rainbow-gradient.jpg");
const JPEG_RADIAL_GLOW: &[u8] =
    include_bytes!("../../web/samples/gradients/orange-glow-gradient.jpg");

#[test]
fn native_fixture_keeps_two_gradients_and_a_solid_object() {
    let settings = Settings {
        tracer: Tracer::LayeredColor,
        gradient_mode: GradientMode::Auto,
        ..Settings::default()
    };
    let traced = vectorize_bytes(SOURCE, &settings).unwrap();
    assert_eq!(traced.svg.matches("<linearGradient ").count(), 1);
    assert_eq!(traced.svg.matches("<radialGradient ").count(), 1);
    assert_eq!(traced.svg.matches("fill=\"url(#").count(), 2);
    assert_eq!(traced.svg.matches("<path ").count(), 3);
    assert_eq!(traced.svg.matches("id=\"layered-object-").count(), 3);
}

#[test]
fn jpeg_gradient_sample_is_decoded_and_detected_deterministically() {
    let settings = Settings {
        tracer: Tracer::LayeredColor,
        gradient_mode: GradientMode::Auto,
        ..Settings::default()
    };
    let first = vectorize_bytes(JPEG_GRADIENT, &settings).unwrap();
    let second = vectorize_bytes(JPEG_GRADIENT, &settings).unwrap();
    assert!(first.svg.contains("<linearGradient "));
    assert_eq!(first.svg, second.svg);
}

#[test]
fn jpeg_radial_glow_is_detected_as_one_radial_gradient() {
    let settings = Settings {
        tracer: Tracer::LayeredColor,
        gradient_mode: GradientMode::Auto,
        ..Settings::default()
    };
    let traced = vectorize_bytes(JPEG_RADIAL_GLOW, &settings).unwrap();
    assert_eq!(traced.svg.matches("<radialGradient ").count(), 1);
    assert_eq!(traced.svg.matches("fill=\"url(#").count(), 1);
}
