use crate::contract::{ParityDiff, ParityReport};

const BLOCK: u32 = 16;
/// Per-channel difference below which a pixel counts as matching.
const CHANNEL_TOLERANCE: i32 = 32;

struct Image {
    width: u32,
    height: u32,
    channels: usize,
    line_size: usize,
    pixels: Vec<u8>,
}

fn decode(png: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("PNG too large")?];
    let info = reader.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    Ok(Image {
        width: info.width,
        height: info.height,
        channels: info.color_type.samples(),
        line_size: info.line_size,
        pixels,
    })
}

fn pixel(image: &Image, x: u32, y: u32) -> &[u8] {
    let row = &image.pixels[y as usize * image.line_size..][..image.line_size];
    let start = x as usize * image.channels;
    &row[start..start + image.channels]
}

fn pixels_match(a: &[u8], b: &[u8]) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (i32::from(*x) - i32::from(*y)).abs() <= CHANNEL_TOLERANCE)
}

/// Scores two screenshots of the same screen/breakpoint against each other: `1.0` when every
/// pixel matches within tolerance, falling towards `0.0` as more of the frame differs. Images
/// of different sizes are compared over their shared top-left region, and any pixel outside it
/// counts as a difference, so cropping or resizing one side lowers the score rather than
/// panicking.
pub fn score(source_png: &[u8], rendered_png: &[u8]) -> Result<ParityReport, String> {
    score_for(source_png, rendered_png, String::new(), String::new())
}

/// As [`score`], labelling the report for `screen`/`breakpoint`.
pub fn score_for(
    source_png: &[u8],
    rendered_png: &[u8],
    screen: String,
    breakpoint: String,
) -> Result<ParityReport, String> {
    let source = decode(source_png)?;
    let rendered = decode(rendered_png)?;

    let width = source.width.max(rendered.width);
    let height = source.height.max(rendered.height);
    let total = (width as u64) * (height as u64);
    if total == 0 {
        return Ok(ParityReport {
            screen,
            breakpoint,
            score: 1.0,
            diffs: Vec::new(),
        });
    }

    let mut matching: u64 = 0;
    let mut diffs = Vec::new();
    let mut by = 0;
    while by < height {
        let bh = BLOCK.min(height - by);
        let mut bx = 0;
        while bx < width {
            let bw = BLOCK.min(width - bx);
            let mut block_matching = 0u64;
            let block_total = u64::from(bw) * u64::from(bh);
            for y in by..by + bh {
                for x in bx..bx + bw {
                    let in_bounds = x < source.width
                        && y < source.height
                        && x < rendered.width
                        && y < rendered.height;
                    if in_bounds && pixels_match(pixel(&source, x, y), pixel(&rendered, x, y)) {
                        block_matching += 1;
                    }
                }
            }
            matching += block_matching;
            if block_matching < block_total {
                diffs.push(ParityDiff {
                    x: bx,
                    y: by,
                    width: bw,
                    height: bh,
                });
            }
            bx += BLOCK;
        }
        by += BLOCK;
    }

    Ok(ParityReport {
        screen,
        breakpoint,
        score: matching as f64 / total as f64,
        diffs,
    })
}
