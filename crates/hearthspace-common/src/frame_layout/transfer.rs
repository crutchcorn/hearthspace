//! Cross-output moves preserve widget identities and commit both arrangements together.
use super::{FrameLayout, LayoutTarget, TargetKind};

impl FrameLayout {
    pub fn transfer_target_to(
        &mut self,
        target: &LayoutTarget,
        destination: &mut Self,
    ) -> Result<LayoutTarget, &'static str> {
        if !matches!(target.kind, TargetKind::Widget | TargetKind::Group) {
            return Err("only widgets and groups have transferable ownership");
        }
        let mut source = self.clone();
        let mut next = destination.clone();
        let placement = source.placement(target);
        let members = if target.kind == TargetKind::Group {
            source
                .groups
                .get(&target.id)
                .ok_or("group disappeared")?
                .members
                .clone()
        } else {
            vec![target.clone()]
        };
        for member in &members {
            if member.kind == TargetKind::Widget {
                let id = member.id.parse().map_err(|_| "invalid widget identity")?;
                source
                    .widgets
                    .transfer_to(id, &mut next.widgets)
                    .map_err(|_| "could not transfer widget")?;
            }
            source.remove_target(member);
            next.remove_target(member);
        }
        let moved = if target.kind == TargetKind::Group {
            let mut group = self.groups[&target.id].clone();
            if next.groups.contains_key(&group.id) {
                group.id = (1u64..)
                    .map(|n| format!("group-{n}"))
                    .find(|id| !next.groups.contains_key(id))
                    .expect("finite groups");
            }
            let moved = LayoutTarget::new(TargetKind::Group, &group.id);
            next.groups.insert(group.id.clone(), group);
            next.placements.insert(moved.key(), placement);
            moved
        } else {
            next.placements.insert(target.key(), placement);
            target.clone()
        };
        source.validate()?;
        next.validate()?;
        *self = source;
        *destination = next;
        Ok(moved)
    }
}
