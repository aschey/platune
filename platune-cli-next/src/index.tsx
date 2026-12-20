import { Command } from "commander";
import { commands } from "./commands";
import "./patchCommander";
import { CommandContext, type CommandProps } from "./commandContext";
import { ManagementClient } from "platune-client";

import { createCliRenderer } from "@opentui/core";
import { createDefaultOpenTuiKeymap } from "@opentui/keymap/opentui";
import { KeymapProvider, useBindings, useKeymap } from "@opentui/keymap/react";

import {
  registerDefaultKeys,
  registerExCommands,
  registerMetadataFields,
} from "@opentui/keymap/addons";
import { createRoot } from "@opentui/react";
import { CommandPalette } from "./components/ui/command-palette";
import { createContext, Suspense, useContext, useState } from "react";
import { Menu } from "./components/ui/menu";
import { Folders } from "./components/ui/folders";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";

const App = () => {
  const commandProps = useContext(CommandContext);
  useBindings(() => ({
    commands: commands.map((c) => ({
      name: [c.namespace, c.name].filter((c) => !!c).join("."),
      namespace: "excommands",
      aliases: c.aliases,
      title: c.title,
      desc: c.desc,
      run() {
        c.action(commandProps);
      },
    })),
    bindings: [{ key: "q", cmd: "app.quit" }],
  }));

  const keymap = useKeymap();
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);

  return (
    <>
      <text onMouseDown={() => setPaletteOpen(true)}>show keymap</text>

      <CommandPalette
        isOpen={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        commands={keymap.getCommandEntries().map((c) => ({
          id: c.command.name.substring(1),
          label: c.command.name.substring(1),
          onSelect: () => {
            keymap.dispatchCommand(c.command.name);
          },
        }))}
      />

      <Folders />
    </>
  );
};

const runTui = async () => {
  const renderer = await createCliRenderer();
  const keymap = createDefaultOpenTuiKeymap(renderer);
  registerDefaultKeys(keymap);
  registerExCommands(keymap);
  registerMetadataFields(keymap);

  renderer.keyInput.on("keypress", (key) => {
    if (key.name === "`") {
      key.preventDefault();
      renderer.console.toggle();
    }
  });
  const commandProps: CommandProps = {
    managementClient: new ManagementClient(),
  };
  const queryClient = new QueryClient();

  createRoot(renderer).render(
    <KeymapProvider keymap={keymap}>
      <QueryClientProvider client={queryClient}>
        <CommandContext value={commandProps}>
          <App />
        </CommandContext>
      </QueryClientProvider>
    </KeymapProvider>,
  );
};

const runCli = () => {
  const props: CommandProps = {
    managementClient: new ManagementClient(),
  };
  const program = new Command();
  program.action(runTui);
  const namespaceMap: Record<string, Command> = {};
  for (let command of commands) {
    let parentCommand = program;
    if (command.namespace) {
      if (!(command.namespace in namespaceMap)) {
        namespaceMap[command.namespace] = program.command(command.namespace);
      }
      parentCommand = namespaceMap[command.namespace]!;
    }
    const newCommand = parentCommand.command(command.name);
    newCommand.action(() => command.action(props));
  }
  program.parse();
};

runCli();
