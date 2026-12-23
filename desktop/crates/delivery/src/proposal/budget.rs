//! What a proposal may cost a month. The server keeps it as a constraint (`budget_monthly_usd`) and marks
//! what is over it with an unmet requirement (`budget:80`).

use sdi_client::models::{Proposal, ProposalOption};

const MARK: &str = "budget:";

/// The first amount in a text: `80` of "Monthly budget of $80".
fn amount(text: &str) -> Option<f64> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let number: String = text[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
        .filter(|c| *c != ',')
        .collect();
    number.trim_end_matches('.').parse().ok().filter(|n| *n > 0.)
}

pub fn of(proposal: &Proposal) -> Option<f64> {
    let agreed = proposal.constraints.iter().find(|c| c.key.starts_with("budget"));
    let marked = || {
        let unmet = proposal.options.iter().flat_map(|o| &o.unmet_requirements);
        unmet.filter_map(|r| r.strip_prefix(MARK)).find_map(amount)
    };
    agreed
        .and_then(|c| amount(&c.key).or_else(|| amount(&c.description)))
        .or_else(marked)
}

/// How much an option is over the budget a month; `None` when it fits.
pub fn over(option: &ProposalOption, budget: Option<f64>) -> Option<f64> {
    let marked = option.unmet_requirements.iter().any(|r| r.starts_with(MARK));
    let excess = budget.map_or(0., |b| option.estimated_monthly_cost_usd - b);
    (marked || excess > 0.).then_some(excess.max(0.))
}

/// What the project does not have yet that the option needs. The budget is said beside the cost.
pub fn missing(option: &ProposalOption) -> Vec<String> {
    let unmet = option.unmet_requirements.iter();
    unmet.filter(|r| !r.starts_with(MARK)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use sdi_client::models::Constraint;

    use super::*;

    fn option(cost: f64, unmet: &[&str]) -> ProposalOption {
        ProposalOption {
            estimated_monthly_cost_usd: cost,
            unmet_requirements: unmet.iter().map(|r| r.to_string()).collect(),
            ..Default::default()
        }
    }

    fn proposal(constraint: Option<(&str, &str)>, options: Vec<ProposalOption>) -> Proposal {
        let constraints = constraint.map(|(key, description)| Constraint {
            key: key.into(),
            description: description.into(),
            ..Default::default()
        });
        Proposal {
            constraints: constraints.into_iter().collect(),
            options,
            ..Default::default()
        }
    }

    #[test]
    fn a_budget_is_read_from_the_constraint_or_else_from_a_mark() {
        let marked = || vec![option(62., &[]), option(140., &["k8s:manifests", "budget:80"])];
        for (constraint, budget) in [
            (
                Some(("budget_monthly_usd", "Monthly budget of $1,200.50.")),
                Some(1200.5),
            ),
            (Some(("budget_monthly_usd:20", "Budget")), Some(20.)),
            (Some(("networking", "Private networking on port 443")), Some(80.)),
            (None, Some(80.)),
        ] {
            assert_eq!(of(&proposal(constraint, marked())), budget, "{constraint:?}");
        }
        assert_eq!(of(&proposal(None, vec![option(62., &[])])), None);
    }

    #[test]
    fn an_option_is_over_by_its_cost_or_by_its_mark() {
        assert_eq!(over(&option(140., &[]), Some(80.)), Some(60.));
        assert_eq!(over(&option(140., &["budget:80"]), None), Some(0.));
        assert_eq!(over(&option(80., &[]), Some(80.)), None);
        assert_eq!(over(&option(140., &[]), None), None);
        assert_eq!(missing(&option(1., &["budget:80", "k8s:manifests"])), ["k8s:manifests"]);
    }
}
