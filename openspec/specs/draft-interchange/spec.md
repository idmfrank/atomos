# Draft interchange Specification

## Purpose

Let the owner review changes to one selected requirement outside the private graph and bring them back without copying private metadata or silently overwriting local edits.

## Requirements

### Requirement: Scoped export

The project SHALL preview one active revision as a bounded OpenSpec main specification with a separately retained private base reference.

#### Scenario: Limited disclosure

- **WHEN** the owner selects the restricted profile
- **THEN** include only the key, requirement and scenario with fixed purpose placeholders and omit project identity, source, decisions, work and proof data from the Markdown

### Requirement: Reconcile one draft

The project SHALL compare a supported snapshot against the exact retained base and the current draft without changing either during preview.

#### Scenario: Disjoint changes

- **WHEN** the owner and editor change different fields
- **THEN** preview the combination, keeping the current private source and undisclosed fields

#### Scenario: Divergent changes

- **WHEN** both sides change the same field differently
- **THEN** identify conflicting fields without allowing application

#### Scenario: Invalid source

- **WHEN** the base is foreign or unavailable, a key is renamed, an omitted field is edited or the document has unsupported content
- **THEN** refuse the request without partially importing any data

### Requirement: Explicit application and lifecycle

The command SHALL recheck the exact staged result and current revision before applying a separately authorized change and SHALL preserve independent review and evidence histories.

#### Scenario: Changed basis

- **WHEN** the generation, revision or incoming document changes after preview
- **THEN** refuse the obsolete application without writing

#### Scenario: Archived or forgotten

- **WHEN** a draft is archived or forgotten
- **THEN** remove it from active selection and prevent previous exports from updating a reactivated or recreated draft
