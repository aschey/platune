import type { Command } from "commander";
import type { CommandProps } from "./commandContext";

export const register = <C extends Command, T>(
  command: C,
  props: CommandProps,
  plugin: (command: C, props: CommandProps) => T,
) => {
  return plugin(command, props);
};

export const defineCommanderPlugin = <T>(
  plugin: (command: Command, props: CommandProps) => T,
) => {
  return plugin;
};
