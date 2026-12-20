import { ManagementClient } from "platune-client";
import { createContext } from "react";

export interface CommandProps {
  managementClient: ManagementClient;
}

export const CommandContext = createContext<CommandProps>({} as CommandProps);
