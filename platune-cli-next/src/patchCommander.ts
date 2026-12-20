import { Command } from "commander";
import { register } from "./register.ts";
import type { CommandProps } from "./commandContext.ts";
import type { AppCommand } from "./commands/index.ts";

declare module "commander" {
  interface Command {
    register(
      context: CommandProps,
      plugin: (command: this, context: CommandProps) => AppCommand,
    ): AppCommand;
  }
}

Command.prototype.register = function (
  this: Command,
  props: CommandProps,
  plugin: (command: typeof this, props: CommandProps) => AppCommand,
) {
  return register(this, props, plugin);
};
