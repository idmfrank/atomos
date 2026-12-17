# Project workspace preview

Open [index.html](index.html) from a local checkout in a modern browser with JavaScript enabled. Keep the directory structure and sibling assets in place. There is no package install, server, sign-in or build. Use fictional inputs only. The page holds the entire demo in memory for this tab. Reload to restore the examples.

## Try a return visit

1. Open **Atlas Catalog**. Without opening details, identify the decision you own, why it matters and what each option changes.
2. Open **View evidence**. Compare the result of the check with the target. Return to the conversation. Review an option and go back, then record a choice. Recording a decision cannot publish a catalog.
3. Start a draft, switch projects and return. Use the lightning button to ask where you left off. Try **Search history** or **Ctrl K**. Select an entry to return to its position. Activity lists instance and provider entries for this project.
4. Open **Prototype** and simulate a usage limit. Switch projects and run a local check. Manage the pause and simulate recovery. Return to the original project to see the brief. Try another pause and cancel it.
5. Create a project with a fictional repository such as `studio/harbor`. The page checks the label locally. It never reads, creates or changes a Git repository.

On a narrow screen, use the menu to reach projects. Navigate with Tab and Shift+Tab. Enter sends a message, Shift+Enter starts another line and Escape closes a dialog or the project list. Try “status”, “run a check” and “what do you recommend?” Other messages can be kept as notes. Responses are scripted.

## What this evaluates

The [proposed workspace](../openspec/changes/design-project-conversation/design.md) separates an instance observation from a provider suggestion and an owner decision. Pip is a fictional instance. The OpenAI label illustrates attribution. No provider is connected. The [usage pause](../docs/provider-feasibility.md#what-the-owner-sees) is a simulation. Recovery requires an explicit demo action. Cancellation ends the simulation.

This preview has no persistent history, account access, telemetry, task dispatch, repository binding, network requests or automatic recovery. It does not open a live project or collect feedback. Test owner comprehension separately from automated behavior. Keep private profiles, screenshots, inputs and trial results out of the repository.

## Check the prototype

Run `node --test prototype/model.test.js` from the repository root. The built-in test runner checks project isolation, both decision paths, note limits, simulated admission and recovery. Also verify the steps above in a browser at desktop and phone widths, including keyboard focus, literal markup in a note, unread results and cancellation. A reload intentionally discards the entire simulation.
