//! The observe block: metrics with bounded labels, and span/log attributes whose privacy class
//! allows them into telemetry. Identifiers that operators may hide (`@hideable` types, such as a
//! user id, a username or an address) are allowed in spans and logs; content and secrets never.

use crate::ModelOptions;
use crate::ctx::{Ctx, DefAst};
use crate::ir::{Class, Field, Loc, Metric, MetricKind, Port, SpanDecl, Ty};
use crate::types::{Site, lower_ty};
use portolan_syntax::ast::Signal;
use portolan_syntax::{Code, FileId};

/// Standard OpenTelemetry attributes every port may use.
const OTEL_ATTRIBUTES: &[&str] = &[
    "error.type",
    "server.address",
    "server.port",
    "db.system.name",
    "http.response.status_code",
    "otel.status_code",
];

pub fn lower_observe(
    ctx: &mut Ctx<'_>,
    file: FileId,
    port: &Port,
    fields: &[Field],
    signals: &[Signal],
    opts: &ModelOptions,
) -> (Vec<Metric>, Vec<SpanDecl>) {
    let mut metrics = Vec::new();
    let mut spans = Vec::new();
    for s in signals {
        match s {
            Signal::Metric(m) => {
                let loc = Loc { file, span: m.span };
                let kind = match m.kind.text.as_str() {
                    "counter" => MetricKind::Counter,
                    "updown" => MetricKind::UpDown,
                    "gauge" => MetricKind::Gauge,
                    "histogram" => MetricKind::Histogram,
                    other => {
                        let kloc = Loc {
                            file,
                            span: m.kind.span,
                        };
                        let hint = "use counter, updown, gauge or histogram";
                        ctx.error_hint(
                            Code::BadMetricKind,
                            format!("`{other}` is not a metric kind"),
                            kloc,
                            "unknown kind",
                            hint,
                        );
                        continue;
                    }
                };
                let mut labels = Vec::new();
                let mut series: u64 = 1;
                for l in &m.labels {
                    let lloc = Loc { file, span: l.span };
                    let (u, _) = lower_ty(ctx, file, &l.ty, Site::Use);
                    match enum_size(ctx, &u.ty) {
                        Some((key, n)) => {
                            series = series.saturating_mul(n);
                            labels.push((l.name.text.clone(), key));
                        }
                        None if forbidden(u.class) => {
                            class_error(ctx, lloc, &l.name.text, u.class, "a metric label")
                        }
                        None => {
                            let hint = "declare an enum of the allowed values; ids and counts are unbounded";
                            ctx.error_hint(
                                Code::LabelNotEnum,
                                format!("label `{}` is not an enum", l.name.text),
                                lloc,
                                "unbounded label",
                                hint,
                            );
                        }
                    }
                }
                for name in m.name.expand() {
                    if series > opts.max_series_per_metric {
                        let msg = format!(
                            "`{name}` has {series} label combinations; the budget is {}",
                            opts.max_series_per_metric
                        );
                        ctx.error_hint(
                            Code::CardinalityOverBudget,
                            msg,
                            loc,
                            "too many series",
                            "drop a label or narrow its enum",
                        );
                    }
                    let unit = m.unit.text.clone();
                    metrics.push(Metric {
                        name,
                        kind,
                        unit,
                        saturation: m.saturation,
                        labels: labels.clone(),
                        series,
                        loc,
                    });
                }
            }
            Signal::Span(sp) | Signal::Log(sp) => {
                let log = matches!(s, Signal::Log(_));
                let names = sp.name.expand();
                for n in &names {
                    check_port_span(
                        ctx,
                        Loc {
                            file,
                            span: sp.name.span,
                        },
                        port,
                        n,
                    );
                }
                let mut attrs = Vec::new();
                for a in &sp.attrs {
                    for name in a.expand() {
                        check_attr(ctx, Loc { file, span: a.span }, fields, &name);
                        attrs.push(name);
                    }
                }
                spans.push(SpanDecl {
                    names,
                    attrs,
                    log,
                    loc: Loc {
                        file,
                        span: sp.span,
                    },
                });
            }
        }
    }
    (metrics, spans)
}

fn enum_size(ctx: &Ctx<'_>, ty: &Ty) -> Option<(String, u64)> {
    let Ty::Named(key) = ty else { return None };
    match ctx.defs.get(key)?.ast {
        DefAst::Enum(e) if e.variants.iter().all(|v| v.fields.is_empty()) => {
            Some((key.clone(), e.variants.len() as u64))
        }
        _ => None,
    }
}

fn forbidden(class: Option<Class>) -> bool {
    matches!(
        class,
        Some(Class::Content | Class::Secret | Class::Personal | Class::Host)
    )
}

fn class_error(ctx: &mut Ctx<'_>, loc: Loc, name: &str, class: Option<Class>, place: &str) {
    let c = class.map_or("unclassified", Class::name);
    let msg = format!("`{name}` is `{c}`; it cannot be {place}");
    ctx.error(
        Code::ClassNotAllowedInTelemetry,
        msg,
        loc,
        "refused by privacy class",
    );
}

fn check_port_span(ctx: &mut Ctx<'_>, loc: Loc, port: &Port, name: &str) {
    let parts: Vec<&str> = name.split('.').collect();
    if parts.first() != Some(&"port") {
        return;
    }
    let ok =
        parts.len() == 3 && parts[1] == port.name && port.ops.iter().any(|o| o.name == parts[2]);
    if !ok {
        let msg = format!("`{name}` does not name an operation of `{}`", port.name);
        let hint = format!("operation spans are named `port.{}.<operation>`", port.name);
        ctx.error_hint(
            Code::SpanNamesUnknownOp,
            msg,
            loc,
            "no such operation",
            &hint,
        );
    }
}

/// An attribute is a standard OTel attribute, or names a declared parameter or fact (by its last
/// segment) whose class may enter spans and logs.
fn check_attr(ctx: &mut Ctx<'_>, loc: Loc, fields: &[Field], name: &str) {
    if OTEL_ATTRIBUTES.contains(&name) {
        return;
    }
    let last = name.rsplit('.').next().unwrap_or(name);
    let Some(f) = fields.iter().find(|f| f.name == last) else {
        let msg = format!("`{name}` names no parameter or fact of this port");
        let hint =
            "its last segment must be a parameter or fact name, or use a standard OTel attribute";
        ctx.error_hint(Code::UnknownAttribute, msg, loc, "unknown attribute", hint);
        return;
    };
    match f.ty.class {
        Some(Class::Content | Class::Secret) => {
            class_error(ctx, loc, name, f.ty.class, "a span or log attribute")
        }
        Some(Class::Personal | Class::Host) if !hideable(ctx, &f.ty.ty) => {
            class_error(
                ctx,
                loc,
                name,
                f.ty.class,
                "a span or log attribute unless its type is @hideable",
            );
            if let Some(d) = ctx.diags.last_mut() {
                d.hint =
                    Some("declare its type alias @hideable, so each profile can hide it".into());
            }
        }
        _ => {}
    }
}

fn hideable(ctx: &Ctx<'_>, ty: &Ty) -> bool {
    let Ty::Named(key) = ty else { return false };
    match ctx.defs.get(key).map(|d| d.ast) {
        Some(DefAst::Alias(a)) => a.ty.annos.iter().any(|x| x.name.text == "hideable"),
        _ => false,
    }
}
