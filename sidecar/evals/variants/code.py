"""Variant 2: the built-in Workflows with each analysis Step done by writing and running Python,
as the app's Coder does. *Plot* stays the app's chart Trait: code runs cannot draw charts."""

from library import Plan, builtin_plan

CODE_ADAPTER = "code"
CHART_ADAPTER = "data-plot"

# Coder's own instructions (builtin.json, "Run Python"), which each Step's task follows.
CODER = (
    "You answer a researcher's request about their files by writing Python, running it and "
    "reporting what it found. Work out what the request needs and compute it with code rather "
    "than guessing. Answer with the numbers and findings the code printed, and say what any file "
    "it saved holds."
)

# Each data Trait's job, as the analysis its code Step does instead.
TASKS = {
    "data-profile": "Report the table's shape, each column's type, its missing values and its "
    "duplicate rows.",
    "data-describe-variables": "Describe each column: for number columns the count, mean, median, "
    "spread and range; for text columns the distinct values and the most common ones. Point out "
    "values that look like typos or stand for missing data.",
    "data-correlations": "Measure how strongly the number columns move together, pair by pair, "
    "with Pearson's coefficient, or Spearman's when the message asks for rank correlations, and "
    "name the strongest pairs.",
    "data-outliers": "Find unusual values in the number columns with the interquartile-range rule "
    "and list the rows that hold them.",
    "data-clusters": "Group similar rows with k-means on the standardised number columns, choose "
    "the number of groups with the silhouette score, and describe each group.",
    "data-compare-groups": "Compare the outcome between the groups the message names: each "
    "group's size, mean and spread, and a suitable test of whether they differ, with its p-value "
    "and effect size.",
    "data-drivers": "Find which columns go with the outcome the message names: fit a suitable "
    "regression and report each column's effect, its uncertainty and how much of the outcome the "
    "model explains. Say that this shows association, not cause.",
    "data-confounders": "Check whether other columns could explain the relation the earlier Steps "
    "found: compare its effect with and without each candidate column and say which ones change "
    "it.",
    "data-trends": "Follow the outcome over the time column: summarise it by period, estimate the "
    "trend and, if the message names a date of a change, compare before and after it.",
}


def code_plan(mini_me: str) -> Plan:
    plan = builtin_plan(mini_me)
    traits = []
    for trait in plan.traits:
        adapter = trait["adapter"]
        if adapter == CHART_ADAPTER or adapter not in TASKS:
            traits.append(trait)
            continue
        task = TASKS[adapter]
        traits.append({**trait, "adapter": CODE_ADAPTER,
                       "instructions": f"{CODER}\n\nIn this Step: {task} Save any table worth "
                                       "keeping as a CSV file in output/."})
    return Plan(mini_me=plan.mini_me, workflow=plan.workflow, traits=traits)
