fn encode(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let mut data = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height {
            for x in 0..width {
                data.extend_from_slice(&pixel(x, y));
            }
        }
        writer.write_image_data(&data).unwrap();
    }
    out
}

#[test]
fn identical_frames_score_one_and_differing_frames_score_below() {
    let width = 64;
    let height = 64;

    let source = encode(width, height, |x, y| {
        [(x * 4) as u8, (y * 4) as u8, 128]
    });
    let identical = source.clone();

    let report = renderwright_render::score(&source, &identical).unwrap();
    assert_eq!(report.score, 1.0);
    assert!(report.diffs.is_empty());

    let differing = encode(width, height, |x, y| {
        if x < width / 2 {
            [255, 0, 0]
        } else {
            [(x * 4) as u8, (y * 4) as u8, 128]
        }
    });

    let report = renderwright_render::score(&source, &differing).unwrap();
    assert!(
        report.score < 0.85,
        "expected a score below 0.85 for a half-different frame, got {}",
        report.score
    );
    assert!(!report.diffs.is_empty());
}
