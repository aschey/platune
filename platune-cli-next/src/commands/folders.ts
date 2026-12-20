import type { Command } from "commander";
import type { CommandProps } from "../commandContext";
import type { AppCommand } from ".";

export const folders: AppCommand = {
  namespace: "folders",
  name: "list",
  title: "List all folders",
  desc: "Shows all configured folders",
  action: async (props: CommandProps) => {
    const folders = await props.managementClient.getAllFolders();
    console.log(folders);
  },
};
