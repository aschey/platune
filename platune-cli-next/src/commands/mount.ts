import type { Command } from "commander";
import type { CommandProps } from "../commandContext";
import type { AppCommand } from ".";

export const mount: AppCommand = {
  namespace: "mount",
  name: "get",
  title: "Get registered mount",
  desc: "Shows registered mount",
  action: async (props: CommandProps) => {
    const mount = await props.managementClient.getRegisteredMount();
    console.log(mount);
  },
};
