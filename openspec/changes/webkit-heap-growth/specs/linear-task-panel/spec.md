## ADDED Requirements

### Requirement: Row tooltips at a constant cost

The panel SHALL show the hover text of a row element without a delay. The number of mounted tooltips SHALL NOT depend on the number of rows. A press, a touch, or leaving the labelled element SHALL leave no tooltip open.

#### Scenario: Thirty rows cost as many tooltips as one row

- **GIVEN** a panel with 1 issue and N mounted tooltip triggers
- **WHEN** the same panel shows 30 issues
- **THEN** it has N mounted tooltip triggers

#### Scenario: The tooltip follows the pointer across a row

- **GIVEN** an issue "Title 1" in state "Todo" assigned to "Ana"
- **WHEN** the pointer goes over the title, the state icon and the assignee
- **THEN** the tooltip reads "Title 1", then "Todo", then "Ana"

#### Scenario: A press closes the row tooltip

- **GIVEN** the tooltip "Title 1" is open
- **WHEN** the user presses the title
- **THEN** no tooltip is open
