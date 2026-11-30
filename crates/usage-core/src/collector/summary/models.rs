use super::{
    Accumulator, Catalog, Contribution, DateTime, Granularity, Local, NaiveDate, Provider, Utc,
};
use crate::collector::{DayModel, GroupKind, Model};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Models {
    current: Option<(Option<String>, Accumulator)>,
    provider: Provider,
    visible: Vec<Model>,
    remainder: Accumulator,
    has_remainder: bool,
    days: BTreeMap<(NaiveDate, u16), Accumulator>,
}

impl Models {
    pub(super) fn new(provider: Provider) -> Self {
        Self {
            provider,
            ..Self::default()
        }
    }
    pub(super) fn add(&mut self, item: Contribution, catalog: &Catalog, granularity: Granularity) {
        if self
            .current
            .as_ref()
            .is_some_and(|(label, _)| *label != item.model)
        {
            self.flush();
        }
        let index = self.visible.len().min(50) as u16;
        if granularity == Granularity::Day
            && let Some(at) = DateTime::<Utc>::from_timestamp_millis(item.at_ms)
        {
            self.days
                .entry((at.with_timezone(&Local).date_naive(), index))
                .or_default()
                .add(&item, catalog);
        }
        if self.visible.len() >= 50 {
            self.has_remainder = true;
            self.remainder.add(&item, catalog);
        } else {
            self.current
                .get_or_insert_with(|| (item.model.clone(), Accumulator::default()))
                .1
                .add(&item, catalog);
        }
    }

    fn flush(&mut self) {
        if let Some((label, totals)) = self.current.take() {
            self.visible.push(Model {
                provider: self.provider,
                group: if label.is_some() {
                    GroupKind::Named
                } else {
                    GroupKind::Unknown
                },
                label: label.unwrap_or_else(|| "Unknown model".into()),
                totals: totals.finish(),
            });
        }
    }

    pub(super) fn finish(
        mut self,
        models: &mut Vec<Model>,
        days: &mut Vec<DayModel>,
        overflow: &mut Vec<Provider>,
    ) {
        self.flush();
        if self.has_remainder {
            overflow.push(self.provider);
            self.visible.push(Model {
                provider: self.provider,
                group: GroupKind::Other,
                label: "Other models".into(),
                totals: self.remainder.finish(),
            });
        }
        let offset = models.len() as u16;
        models.extend(self.visible);
        days.extend(
            self.days
                .into_iter()
                .map(|((date, index), totals)| DayModel {
                    date,
                    group_index: offset + index,
                    totals: totals.finish(),
                }),
        );
    }
}
