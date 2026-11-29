use super::Tone;
use crate::usage::cost::Model;
use usage_core::{Status, Totals};

pub(super) const HEIGHT: f32 = 158.0;

pub(super) const TEMPLATE: &str = "Today ~$999.99M*";

pub(super) fn platform_note(claude: &super::Source, codex: &super::Source) -> Option<&'static str> {
    use super::Source;
    match (claude, codex) {
        (Source::Unsupported, Source::Unsupported) => {
            Some("Allowances are not available on this platform.")
        }
        (Source::Unsupported, _) => Some("Claude allowances are not available on this platform."),
        (_, Source::Unsupported) => Some("Codex allowances are not available on this platform."),
        _ => None,
    }
}

pub(super) fn without_allowances(
    claude: &super::Source,
    codex: &super::Source,
) -> super::summary::Panel {
    use super::summary::{Body, Panel};
    let text = platform_note(claude, codex).unwrap_or("Allowance reads are off.");
    Panel {
        updated: None,
        stale: None,
        failure: None,
        body: Body::Message {
            text: text.into(),
            hint: None,
            tone: Tone::Unavailable,
        },
    }
}

pub(super) fn paint(
    painter: &eframe::egui::Painter,
    roles: &crate::theme::Roles,
    rect: eframe::egui::Rect,
    top: f32,
    model: &Model,
    platform_note: Option<&str>,
) {
    use eframe::egui::{Align2, FontId, pos2};
    let left = rect.left() + 16.0;
    let right = rect.right() - 16.0;
    let text = |x, y, align, text: &str, size, color| {
        painter.text(
            pos2(x, top + y),
            align,
            text,
            FontId::proportional(size),
            color,
        );
    };
    text(
        left,
        20.0,
        Align2::LEFT_CENTER,
        "Estimated cost",
        13.0,
        roles.tx,
    );
    for (label, y, totals) in [
        (
            "Today",
            46.0,
            model.summary.as_ref().map(|summary| &summary.today),
        ),
        (
            "Last 30 days",
            86.0,
            model.summary.as_ref().map(|summary| &summary.last_30_days),
        ),
    ] {
        text(left, y, Align2::LEFT_CENTER, label, 12.0, roles.tx2);
        let price = totals
            .map(|totals| amount(totals, false))
            .unwrap_or_else(|| "Unavailable".into());
        let ink = if stale(model) || totals.is_none_or(|totals| totals.estimate.is_none()) {
            roles.tx3
        } else {
            roles.tx
        };
        text(right, y, Align2::RIGHT_CENTER, &price, 12.0, ink);
        let tokens = totals
            .map(crate::usage::paint::token_label)
            .unwrap_or_else(|| "Unavailable".into());
        text(
            right,
            y + 17.0,
            Align2::RIGHT_CENTER,
            &format!("{tokens} tokens"),
            11.0,
            roles.tx3,
        );
    }
    let note = if stale(model) {
        "Waiting for a current cost summary"
    } else {
        "API list rates · not your subscription bill"
    };
    text(left, 125.0, Align2::LEFT_CENTER, note, 11.0, roles.tx3);
    text(
        left,
        143.0,
        Align2::LEFT_CENTER,
        platform_note.unwrap_or("All saved providers · * partial estimate"),
        11.0,
        roles.tx3,
    );
}

pub(super) fn stale(model: &Model) -> bool {
    model.summary.as_ref().is_none_or(|summary| {
        matches!(
            summary.status,
            Status::Stale | Status::Error | Status::Incompatible | Status::WaitingToClear
        )
    })
}

pub(super) fn label(model: &Model) -> (String, Tone) {
    let tone = if stale(model) {
        Tone::Stale
    } else if model
        .summary
        .as_ref()
        .is_none_or(|summary| summary.today.estimate.is_none())
    {
        Tone::Unavailable
    } else {
        Tone::Normal
    };
    let value = model
        .summary
        .as_ref()
        .map(|summary| amount(&summary.today, true))
        .unwrap_or_else(|| "—".into());
    (format!("Today {value}"), tone)
}

pub(super) fn amount(totals: &Totals, compact: bool) -> String {
    let Some(cost) = &totals.estimate else {
        return if compact { "—" } else { "Unavailable" }.into();
    };
    if !cost.usd.is_finite() || cost.usd < 0.0 {
        return if compact { "—" } else { "Unavailable" }.into();
    }
    let partial = cost.partial || totals.partial;
    if !compact {
        let price = if cost.usd > 0.0 && cost.usd < 0.000001 {
            "< USD 0.000001".into()
        } else {
            format!("USD {:.6}", cost.usd)
        };
        return if partial {
            format!("{price} (partial)")
        } else {
            price
        };
    }
    let value = if cost.usd >= 999_995_000.0 {
        ">$999M".into()
    } else if cost.usd >= 999_995.0 {
        format!("~${:.2}M", cost.usd / 1_000_000.0)
    } else if cost.usd >= 999.995 {
        format!("~${:.2}K", cost.usd / 1_000.0)
    } else if cost.usd > 0.0 && cost.usd < 0.01 {
        "<$0.01".into()
    } else {
        format!("~${:.2}", cost.usd)
    };
    if partial { format!("{value}*") } else { value }
}

#[cfg(test)]
mod tests;
