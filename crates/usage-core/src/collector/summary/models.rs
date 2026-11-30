use super::{
    Accumulator, Catalog, Contribution, DateTime, Granularity, Local, NaiveDate, Provider, Utc,
};
use crate::collector::{DayModel, GroupKind, Model};
use std::collections::BTreeMap;

#[derive(Default)]
struct Group {
    total: Accumulator,
    days: BTreeMap<NaiveDate, Accumulator>,
}

impl Group {
    fn add(&mut self, item: &Contribution, catalog: &Catalog, granularity: Granularity) {
        self.total.add(item, catalog);
        if granularity == Granularity::Day
            && let Some(at) = DateTime::<Utc>::from_timestamp_millis(item.at_ms)
        {
            self.days
                .entry(at.with_timezone(&Local).date_naive())
                .or_default()
                .add(item, catalog);
        }
    }

    fn merge(&mut self, other: Self) {
        self.total.merge(other.total);
        for (date, total) in other.days {
            self.days.entry(date).or_default().merge(total);
        }
    }
}

#[derive(Default)]
pub(super) struct Models {
    provider: Provider,
    visible: BTreeMap<Option<String>, Group>,
    remainder: Group,
    has_remainder: bool,
}

impl Models {
    pub(super) fn new(provider: Provider) -> Self {
        Self {
            provider,
            ..Self::default()
        }
    }

    pub(super) fn add(&mut self, item: Contribution, catalog: &Catalog, granularity: Granularity) {
        if let Some(group) = self.visible.get_mut(&item.model) {
            group.add(&item, catalog, granularity);
            return;
        }
        if self.visible.len() == 50 {
            self.has_remainder = true;
            if self
                .visible
                .last_key_value()
                .is_some_and(|(last, _)| item.model > *last)
            {
                self.remainder.add(&item, catalog, granularity);
                return;
            }
            if let Some((_, group)) = self.visible.pop_last() {
                self.remainder.merge(group);
            }
        }
        let mut group = Group::default();
        group.add(&item, catalog, granularity);
        self.visible.insert(item.model, group);
    }

    pub(super) fn finish(
        self,
        models: &mut Vec<Model>,
        days: &mut Vec<DayModel>,
        overflow: &mut Vec<Provider>,
    ) {
        let mut groups: Vec<_> = self
            .visible
            .into_iter()
            .map(|(label, group)| {
                let kind = if label.is_some() {
                    GroupKind::Named
                } else {
                    GroupKind::Unknown
                };
                (label.unwrap_or_else(|| "Unknown model".into()), kind, group)
            })
            .collect();
        if self.has_remainder {
            overflow.push(self.provider);
            groups.push(("Other models".into(), GroupKind::Other, self.remainder));
        }
        // D138: assign identities only after unordered admission and eviction have settled.
        for (label, kind, group) in groups {
            let group_index = models.len() as u16;
            models.push(Model {
                provider: self.provider,
                group: kind,
                label,
                totals: group.total.finish(),
            });
            days.extend(group.days.into_iter().map(|(date, total)| DayModel {
                date,
                group_index,
                totals: total.finish(),
            }));
        }
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.visible.len()
    }
}
