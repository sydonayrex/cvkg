//! SVG parsing helpers and free functions.

use cvkg_core::svg_animation::{CalcMode, SvgAnimation};

/// Parse SVG animation elements from raw SVG/XML bytes.
pub fn parse_svg_animations(data: &[u8]) -> Vec<SvgAnimation> {
    let mut out = Vec::new();
    let Ok(xml) = std::str::from_utf8(data) else {
        return out;
    };
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return out;
    };

    for node in doc.descendants() {
        let name = node.tag_name().name();
        if name != "animate"
            && name != "animateTransform"
            && name != "set"
            && name != "animateMotion"
        {
            continue;
        }

        let target_id = node
            .attribute("href")
            .or_else(|| node.attribute(("http://www.w3.org/1999/xlink", "href")))
            .or_else(|| node.attribute("xlink:href"))
            .or_else(|| node.parent_element().and_then(|p| p.attribute("id")))
            .unwrap_or("")
            .trim_start_matches('#')
            .to_string();
        if target_id.is_empty() {
            continue;
        }

        let attribute_name = node
            .attribute("attributeName")
            .unwrap_or("transform")
            .to_string();
        let duration = parse_duration(node.attribute("dur").unwrap_or("1s"));
        let begin = parse_duration(node.attribute("begin").unwrap_or("0s"));
        let repeat_count = parse_repeat(node.attribute("repeatCount"));
        let fill_freeze = node
            .attribute("fill")
            .is_some_and(|v| v.eq_ignore_ascii_case("freeze"));
        let calc_mode = match node
            .attribute("calcMode")
            .unwrap_or("linear")
            .to_ascii_lowercase()
            .as_str()
        {
            "discrete" => CalcMode::Discrete,
            "spline" => CalcMode::Spline,
            _ => CalcMode::Linear,
        };
        let transform_type = node.attribute("type").unwrap_or("").to_string();

        let (keyframe_values, keyframe_strings) = if name == "set" {
            let to = node.attribute("to").unwrap_or("0");
            parse_values_list(to)
        } else if let Some(values) = node.attribute("values") {
            parse_values_list(values)
        } else {
            let from = node
                .attribute("from")
                .unwrap_or_else(|| default_from(&attribute_name));
            let to = node
                .attribute("to")
                .unwrap_or_else(|| default_to(&attribute_name));
            parse_values_list(&format!("{from};{to}"))
        };

        let key_times = node
            .attribute("keyTimes")
            .map(parse_f32_list)
            .unwrap_or_default();
        let key_splines = parse_key_splines(node.attribute("keySplines"));

        let motion_path = if name == "animateMotion" {
            let d_opt = node.attribute("path").map(str::to_string).or_else(|| {
                node.attribute("href")
                    .or_else(|| node.attribute("xlink:href"))
                    .and_then(|h| {
                        cvkg_core::svg_animation::parse_mpath_data(xml, h.trim_start_matches('#'))
                    })
            });
            d_opt
                .map(|p| cvkg_core::svg_animation::parse_motion_path_points(&p))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let motion_rotate = if name == "animateMotion" {
            node.attribute("rotate").unwrap_or_default().to_string()
        } else {
            String::new()
        };
        let motion_key_points = if name == "animateMotion" {
            node.attribute("keyPoints")
                .map(|s| {
                    s.split(';')
                        .filter_map(|p| p.trim().parse::<f32>().ok())
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let motion_origin = if name == "animateMotion" {
            node.attribute("origin").unwrap_or_default().to_string()
        } else {
            String::new()
        };
        let motion_key_times = if name == "animateMotion" {
            node.attribute("keyTimes")
                .map(|s| {
                    s.split(';')
                        .filter_map(|p| p.trim().parse::<f32>().ok())
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        out.push(SvgAnimation {
            target_id,
            attribute_name,
            keyframe_values,
            keyframe_strings,
            key_times,
            key_splines,
            calc_mode,
            begin,
            duration,
            repeat_count,
            fill_freeze,
            transform_type,
            vertex_range: 0..0,
            path_length: 0.0,
            motion_path,
            motion_rotate,
            motion_key_points,
            motion_origin,
            motion_key_times,
        });
    }

    out
}

fn parse_duration(s: &str) -> f32 {
    let s = s.trim();
    if s.eq_ignore_ascii_case("indefinite") {
        return f32::INFINITY;
    }
    if let Some(ms) = s.strip_suffix("ms") {
        return ms.trim().parse::<f32>().unwrap_or(1000.0) / 1000.0;
    }
    if let Some(sec) = s.strip_suffix('s') {
        return sec.trim().parse::<f32>().unwrap_or(1.0);
    }
    s.parse::<f32>().unwrap_or(1.0)
}
fn parse_repeat(s: Option<&str>) -> Option<u32> {
    let s = s?.trim();
    if s.eq_ignore_ascii_case("indefinite") {
        return None;
    }
    s.parse::<f32>().ok().map(|v| {
        if v.is_finite() && v > 0.0 {
            v.floor() as u32
        } else {
            0
        }
    })
}
fn parse_f32_list(s: &str) -> Vec<f32> {
    s.split(|c: char| c == ';' || c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.trim().parse::<f32>().ok())
        .collect()
}
fn parse_values_list(s: &str) -> (Vec<f32>, Vec<String>) {
    let parts: Vec<String> = s
        .split(';')
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    let mut nums = Vec::new();
    let mut all_numeric = true;
    for p in &parts {
        if let Ok(v) = p.parse::<f32>() {
            nums.push(v);
        } else {
            all_numeric = false;
            break;
        }
    }
    if all_numeric {
        (nums, Vec::new())
    } else {
        (Vec::new(), parts)
    }
}
fn parse_key_splines(s: Option<&str>) -> Vec<[f32; 4]> {
    let Some(s) = s else {
        return Vec::new();
    };
    s.split(';')
        .filter_map(|seg| {
            let nums = parse_f32_list(seg);
            if nums.len() == 4 {
                Some([nums[0], nums[1], nums[2], nums[3]])
            } else {
                None
            }
        })
        .collect()
}
fn default_from(attr: &str) -> &'static str {
    if attr == "stroke-dashoffset" {
        "1"
    } else {
        "0"
    }
}
fn default_to(attr: &str) -> &'static str {
    match attr {
        "stroke-dashoffset" => "0",
        "opacity" => "1",
        "transform" => "360",
        _ => "1",
    }
}

// --- SVG Helpers ---

pub(crate) fn usvg_to_lyon(path: &usvg::Path, transform: usvg::Transform) -> lyon::path::Path {
    let mut builder = lyon::path::Path::builder();
    let mut is_open = false;
    let tx = |p: usvg::tiny_skia_path::Point| -> lyon::math::Point {
        let nx = transform.sx * p.x + transform.kx * p.y + transform.tx;
        let ny = transform.ky * p.x + transform.sy * p.y + transform.ty;
        lyon::math::point(nx, ny)
    };
    for segment in path.data().segments() {
        match segment {
            usvg::tiny_skia_path::PathSegment::MoveTo(p) => {
                if is_open {
                    builder.end(false);
                }
                builder.begin(tx(p));
                is_open = true;
            }
            usvg::tiny_skia_path::PathSegment::LineTo(p) => {
                builder.line_to(tx(p));
            }
            usvg::tiny_skia_path::PathSegment::QuadTo(p1, p) => {
                builder.quadratic_bezier_to(tx(p1), tx(p));
            }
            usvg::tiny_skia_path::PathSegment::CubicTo(p1, p2, p) => {
                builder.cubic_bezier_to(tx(p1), tx(p2), tx(p));
            }
            usvg::tiny_skia_path::PathSegment::Close => {
                if is_open {
                    builder.end(true);
                    is_open = false;
                }
            }
        }
    }
    if is_open {
        builder.end(false);
    }
    builder.build()
}
