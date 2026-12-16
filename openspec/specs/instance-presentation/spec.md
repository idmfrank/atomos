# Instance presentation Specification

## Purpose

Give the owner an optional private display card independent of operational identity.

## Requirements

### Requirement: Render locally

The offline renderer SHALL use a local version-one profile and a square PNG to create a self-contained card.

#### Scenario: Independent styling

- **WHEN** the owner selects a display name, portrait, personality line, accent and supported shape
- **THEN** the card presents those choices without connecting to a worker or account

#### Scenario: Existing card

- **WHEN** the destination already contains a card
- **THEN** the renderer refuses to overwrite it

### Requirement: Treat profile fields as display text

The renderer SHALL escape profile text and reject unrecognized fields.

#### Scenario: Markup

- **WHEN** a name contains angle brackets
- **THEN** the card displays escaped text

#### Scenario: Extra authority

- **WHEN** a profile includes an execution grant field
- **THEN** the renderer rejects it
