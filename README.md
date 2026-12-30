# TwinFinder

A fork of [Czkawka and Krokiet](https://github.com/qarmin/czkawka), qarmin's free disk cleanup apps. With added features, and renamed because it's really hard to spell or type its original name.

Has a built-in MCP server so AI agents can use it for you. It finds duplicates, similar images, videos and music, big or empty files, broken files and more. Use the desktop app yourself, or let an agent use the command line. Scans only report what they find; files change only when you or the agent choose to. This fork is tested on Windows only.

To use it, run `cargo build --release --bin twinfinder --bin twinfinder_cli`. `twinfinder.exe` is the desktop app. To add the command line to your agent, run for example `claude mcp add twinfinder -- C:\Tools\twinfinder_cli.exe mcp`; agents that run shell commands can add `--json` to any scan instead. 

The [agent guide](instructions/INSTRUCTION_CLI.md#ai-agents-json-output-and-mcp-server) covers other clients, and the [original README](https://github.com/qarmin/czkawka#readme) covers everything else. 

The code is under the [MIT license](LICENSE_MIT_EVERYTHING_OUTSIDE_ANY_CARGO_APP_LIBRARY); images and audio are under [CC BY 4.0](LICENSE_CC_BY_4_ICONS), and the logo's lettering was changed for this fork.
