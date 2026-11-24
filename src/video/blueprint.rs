use super::Composition;
use serde::Deserialize;
use serde_json::Value;

const REFERENCE: &str = include_str!("../../render/cargo-ship.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quantity {
    value: f64,
    unit: String,
    source_quote: String,
}
#[derive(Deserialize)]
struct Speed {
    value: f64,
    unit: String,
}
impl Speed {
    fn mps(&self) -> Result<f64, String> {
        if !self.value.is_finite() || !(0.0..=1_000_000.0).contains(&self.value) {
            return Err("Vận tốc trong bản phân tích không hợp lệ.".into());
        }
        match self.unit.as_str() {
            "m/s" => Ok(self.value),
            "km/h" => Ok(self.value / 3.6),
            _ => Err("Bản phân tích phải dùng đơn vị vận tốc m/s hoặc km/h.".into()),
        }
    }
}
impl Quantity {
    fn verify(&self, problem: &str) -> Result<(), String> {
        let normalize = |s: &str| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        let quote = normalize(&self.source_quote);
        let original = normalize(problem);
        let valid_quote = !quote.is_empty()
            && original.match_indices(&quote).any(|(start, _)| {
                let before = original[..start].chars().next_back();
                let after = original[start + quote.len()..].chars().next();
                let starts_number = quote
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | ','));
                let ends_number = quote
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_digit());
                (!starts_number
                    || !before
                        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '+' | '-' | '.' | ',')))
                    && (!ends_number
                        || !after.is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | ',')))
            });
        let unit_pattern = match self.unit.as_str() {
            "km/h" => r"km\s*/\s*(?:h|giờ)",
            "m/s" => r"(?:m\s*/\s*s|mét\s*/\s*giây)",
            "s" => r"(?:giây|s)",
            "min" => r"(?:phút|min)",
            _ => return Err("Đơn vị trong bản phân tích chưa được hỗ trợ.".into()),
        };
        let quantities =
            regex::Regex::new(&format!(r"([-+]?\d+(?:[.,]\d+)?)\s*(?:{unit_pattern})\b")).unwrap();
        let has_value = quantities.captures_iter(&quote).any(|capture| {
            capture[1]
                .replace(',', ".")
                .parse::<f64>()
                .is_ok_and(|v| (v - self.value).abs() <= 1e-9 * self.value.abs().max(1.0))
        });
        if !valid_quote || !has_value {
            return Err(
                "Dữ kiện AI trích không khớp câu gốc trong đề. Chưa dựng video bằng số mặc định."
                    .into(),
            );
        }
        Ok(())
    }
    fn speed(&self, problem: &str) -> Result<f64, String> {
        self.verify(problem)?;
        Speed {
            value: self.value,
            unit: self.unit.clone(),
        }
        .mps()
    }
    fn seconds(&self, problem: &str) -> Result<f64, String> {
        self.verify(problem)?;
        let value = match self.unit.as_str() {
            "s" => self.value,
            "min" => self.value * 60.0,
            _ => return Err("Thời gian phải dùng s hoặc min.".into()),
        };
        if !value.is_finite() || value < 0.0 {
            return Err("Thời gian không hợp lệ.".into());
        }
        Ok(value)
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShipPlan {
    initial_speed: Quantity,
    final_speed: Quantity,
    elapsed: Quantity,
    #[serde(default)]
    sample_times: Vec<Quantity>,
    #[serde(default)]
    target_speeds: Vec<Quantity>,
}

pub(super) fn from_plan(plan: &Value, problem: &str) -> Result<Option<Composition>, String> {
    match plan.get("kind").and_then(Value::as_str) {
        Some("custom") => {
            if plan
                .get("brief")
                .and_then(Value::as_str)
                .is_none_or(|s| s.trim().is_empty() || s.len() > 8000)
            {
                return Err("AI chưa lập được kịch bản minh họa.".into());
            }
            return Ok(None);
        }
        Some("cargo_ship_uniform_motion") => {}
        _ => return Err("AI trả loại cảnh chưa hợp lệ trong bản phân tích.".into()),
    }
    let p: ShipPlan = serde_json::from_value(plan.clone())
        .map_err(|_| "Bản phân tích tàu thiếu dữ kiện hoặc đơn vị.")?;
    let v0 = p.initial_speed.speed(problem)?;
    let v1 = p.final_speed.speed(problem)?;
    let t = p.elapsed.seconds(problem)?;
    if !t.is_finite() || !(0.001..=604800.0).contains(&t) || v0 + v1 <= 0.0 {
        return Err(
            "Thời gian hoặc khoảng vận tốc chưa phù hợp với cảnh tàu chuyển động thẳng.".into(),
        );
    }
    if p.sample_times.len() > 8 || p.target_speeds.len() > 8 {
        return Err("Quá nhiều mốc tính toán trong một video.".into());
    }
    let a = (v1 - v0) / t;
    let distance = (v0 + v1) * 0.5 * t;
    let title = if a > 0.0 {
        "Tàu chở hàng tăng tốc đều"
    } else if a < 0.0 {
        "Tàu chở hàng giảm tốc đều"
    } else {
        "Tàu chở hàng chuyển động đều"
    };
    let mut c: Composition =
        serde_json::from_str(REFERENCE).map_err(|_| "Không đọc được mẫu tàu đã kiểm tra.")?;
    let fmt = |v, decimals| number(v, decimals);
    c.title = title.into();
    c.summary = format!(
        "v₀ = {} m/s; v cuối = {} m/s; Δτ = {} s. Gia tốc a = {} m/s². Quãng đường trong {} s: {} m. Chuyển động dùng s(τ)=v₀τ+½aτ².",
        fmt(v0, 3),
        fmt(v1, 3),
        fmt(t, 3),
        fmt(a, 6),
        fmt(t, 3),
        fmt(distance, 3)
    );
    for sample_quantity in p.sample_times {
        let sample = sample_quantity.seconds(problem)?;
        if !sample.is_finite() || sample < 0.0 || sample > t {
            return Err(
                "Mốc câu hỏi nằm ngoài khoảng chuyển động đã mô tả; cần cảnh tùy chỉnh.".into(),
            );
        }
        c.summary.push_str(&format!(
            " Sau {} s: v = {} m/s, s = {} m.",
            fmt(sample, 3),
            fmt(v0 + a * sample, 3),
            fmt(v0 * sample + 0.5 * a * sample * sample, 3)
        ));
    }
    for target in p.target_speeds {
        let speed = target.speed(problem)?;
        if a.abs() < 1e-12 {
            c.summary.push_str(if (speed - v0).abs() < 1e-9 {
                " Vận tốc đích bằng vận tốc không đổi của tàu."
            } else {
                " Tàu không đạt vận tốc đích trong chuyển động đều đã cho."
            });
        } else {
            let reach = (speed - v0) / a;
            if reach >= -1e-9 && reach <= t + 1e-9 {
                c.summary.push_str(&format!(
                    " Đạt {} {} sau {} s.",
                    fmt(target.value, 3),
                    target.unit,
                    fmt(reach, 2)
                ));
            } else {
                c.summary
                    .push_str(" Vận tốc đích nằm ngoài khoảng chuyển động đã cho.");
            }
        }
    }
    c.svg = c
        .svg
        .replace("Tàu chở hàng tăng tốc đều", title)
        .replace(
            "Vận tốc đầu: 18 km/h = 5 m/s",
            &format!("Vận tốc đầu: {} m/s", fmt(v0, 3)),
        )
        .replace(
            "Sau 100 s: 36 km/h = 10 m/s",
            &format!("Sau {} s: {} m/s", fmt(t, 3), fmt(v1, 3)),
        )
        .replace(
            "Gia tốc không đổi: a = 0,05 m/s²",
            &format!("Gia tốc: a = {} m/s²", fmt(a, 6)),
        )
        .replace("750 m", &format!("{} m", fmt(distance, 2)))
        .replace("100 giây thực", &format!("{} giây thực", fmt(t, 3)));
    set_svg_text(&mut c.svg, "speedValue", &format!("{} m/s", fmt(v0, 2)));
    set_svg_text(&mut c.svg, "velocityLabel", &format!("{} m/s", fmt(v0, 2)));
    let mut animation = format!(
        "const shipEase=p=>({}*p+{}*p*p)/{};\ntl.set('#shipGroup',{{x:230,y:470}},0);\ntl.fromTo('#shipGroup',{{x:230,y:470}},{{x:1030,y:470,duration:10,ease:shipEase}},3);\ntl.fromTo('#distanceDot',{{attr:{{cx:230}}}},{{attr:{{cx:1030}},duration:10,ease:shipEase}},3);\ntl.fromTo('#velocityArrow',{{attr:{{x2:{}}}}},{{attr:{{x2:{}}},duration:10,ease:'none'}},3);\ntl.set('#phaseLabel',{{text:{}}},3);\n",
        2.0 * v0,
        v1 - v0,
        v0 + v1,
        -80.0 + 200.0 * v0 / v0.max(v1),
        -80.0 + 200.0 * v1 / v0.max(v1),
        serde_json::to_string(if a > 0.0 {
            "Đang tăng tốc đều"
        } else if a < 0.0 {
            "Đang giảm tốc đều"
        } else {
            "Đang chuyển động đều"
        })
        .unwrap()
    );
    for step in 0..=100 {
        let tau = t * step as f64 / 100.0;
        let speed = v0 + a * tau;
        for (id, text) in [
            ("timeValue", format!("{} s", fmt(tau, 2))),
            ("speedValue", format!("{} m/s", fmt(speed, 2))),
            ("velocityLabel", format!("{} m/s", fmt(speed, 2))),
            (
                "distanceValue",
                format!("{} m", fmt(v0 * tau + 0.5 * a * tau * tau, 2)),
            ),
        ] {
            animation.push_str(&format!(
                "tl.set('#{id}',{{text:{}}},{});\n",
                serde_json::to_string(&text).unwrap(),
                3.0 + step as f64 / 10.0
            ));
        }
    }
    if v0 == 0.0 {
        animation.push_str(
            "tl.set('#velocityArrow',{opacity:0},0);tl.set('#velocityArrow',{opacity:1},3.1);\n",
        );
    }
    if v1 == 0.0 {
        animation.push_str("tl.set('#velocityArrow',{opacity:0},13);\n");
    }
    animation.push_str(&format!(
        "tl.set('#phaseLabel',{{text:{}}},13);",
        serde_json::to_string(&format!("Dừng hình: τ = {} s", fmt(t, 2))).unwrap()
    ));
    c.animation = animation;
    c.storyboard = vec![
        "AI trích dữ kiện từ đề; app dựng bằng mẫu tàu đã kiểm tra.".into(),
        "0–3s: Dừng hình giới thiệu trạng thái đầu.".into(),
        format!(
            "3–13s: Tàu chuyển động thẳng; {} giây thực trình chiếu trong 10 giây.",
            fmt(t, 3)
        ),
        format!(
            "13–16s: Dừng hình tại τ = {} s; v = {} m/s; s = {} m.",
            fmt(t, 3),
            fmt(v1, 3),
            fmt(distance, 3)
        ),
    ];
    c.warnings = vec!["AI đọc dữ kiện; hình tàu và bố cục dùng mẫu có sẵn, chuyển động được app tính. Đây không phải hình tàu do model tự vẽ mới.".into(),"Khoảng cách/thời gian được thu gọn. Các số cập nhật ở 101 mốc; tàu chuyển động liên tục theo phương trình.".into()];
    c.validate()?;
    Ok(Some(c))
}

fn number(v: f64, decimals: usize) -> String {
    let text = format!("{v:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ",")
    } else {
        text
    }
}
fn set_svg_text(svg: &mut String, id: &str, text: &str) {
    let re = regex::Regex::new(&format!(
        r#"(<text id="{}"[^>]*>)[^<]*(</text>)"#,
        regex::escape(id)
    ))
    .unwrap();
    *svg = re
        .replace_all(svg, |caps: &regex::Captures| {
            format!("{}{text}{}", &caps[1], &caps[2])
        })
        .into_owned();
}

pub(super) fn compact_reference() -> String {
    let mut c: Composition = serde_json::from_str(REFERENCE).unwrap();
    c.animation = c
        .animation
        .lines()
        .filter(|line| {
            !line.contains("{text:")
                || line.ends_with(",3);")
                || line.ends_with(",3.0);")
                || line.ends_with(",8.0);")
                || line.ends_with(",13.0);")
                || line.ends_with(",13);")
        })
        .collect::<Vec<_>>()
        .join("\n");
    c.warnings = vec!["Ví dụ với nhãn tại τ=0,50,100s; đổi toàn bộ nhãn theo đề thật.".into()];
    serde_json::to_string(&c).unwrap()
}
