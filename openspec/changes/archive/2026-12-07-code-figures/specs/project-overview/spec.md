## MODIFIED Requirements

### Requirement: Featured output
The Overview SHALL show the Project's featured component, drawn as in its reply, under the
summary, with the name of the Mini-Me that made it and a button to remove it from the
Overview. With no featured component the Overview SHALL show no featured block.

#### Scenario: A featured chart
- **WHEN** the user has featured Plotter's chart of yield by altitude
- **THEN** the Overview shows that chart, labelled Plotter, under the summary

#### Scenario: A featured image
- **WHEN** the user has featured the image card of Coder's box plot
- **THEN** the Overview shows that figure, labelled Coder, under the summary

#### Scenario: Removing it
- **WHEN** the user removes the featured chart from the Overview
- **THEN** the featured block disappears and the chart stays in its reply
