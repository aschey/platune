import "./patchGlobal";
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
import { createRoot, useKeyboard } from "@opentui/react";
import { CommandPalette } from "./components/ui/command-palette";
import { StrictMode, useContext, useEffect, useState } from "react";
import { Menu } from "./components/ui/menu";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Tabs } from "./components/ui/tabs";

interface LayoutNode {
  id: number;
  parent?: LayoutNode;
  children: LayoutNode[] | string;
  type: "row" | "column";
}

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

  const root: LayoutNode = {
    id: 0,
    children: [],
    type: "row",
  };

  const [layoutNodes, setLayoutNodes] = useState<Record<number, LayoutNode>>({
    0: root,
  });
  const [layout, setLayout] = useState<LayoutNode[]>([]);
  const [nextId, setNextId] = useState(1);
  const [focusedId, setFocusedId] = useState(0);

  useKeyboard((e) => {
    if (e.name === "?") {
      setPaletteOpen((p) => !p);
      e.preventDefault();
      return;
    }
    const isLeft = e.name === "left";
    const isRight = e.name === "right";
    const isUp = e.name === "up";
    const isDown = e.name === "down";
    const isPrev = isLeft || isUp;
    const isHorizontal = isLeft || isRight;
    const isVertical = isUp || isDown;
    if (e.shift && (isHorizontal || isVertical)) {
      const focused = layoutNodes[focusedId]!;
      if (focusedId === 0) {
        layoutNodes[0]!.type = isHorizontal ? "row" : "column";
      }

      const newChild: LayoutNode = {
        id: nextId,
        type: isHorizontal ? "row" : "column",
        children: nextId.toString(),
      };
      setNextId((n) => n + 1);
      setLayoutNodes((n) => ({ [newChild.id]: newChild, ...n }));
      setFocusedId(newChild.id);
      if (focused.id === 0) {
        (focused.children as LayoutNode[]).push(newChild);
        newChild.parent = focused;
      } else if (
        (focused.parent!.type === "row" && isHorizontal) ||
        (focused.parent!.type === "column" && isVertical)
      ) {
        const siblings = focused.parent!.children as LayoutNode[];
        const idx = siblings.indexOf(focused);
        newChild.parent = focused.parent;
        siblings.splice(isPrev ? idx : idx + 1, 0, newChild);
      } else if (
        (focused.parent!.type === "row" && isVertical) ||
        (focused.parent!.type === "column" && isHorizontal)
      ) {
        const newLayout: LayoutNode = {
          id: nextId + 1,
          type: isHorizontal ? "row" : "column",
          children: [],
        };
        if (focused.parent) {
          const idx = (focused.parent.children as LayoutNode[]).indexOf(
            focused,
          );
          (focused.parent.children as LayoutNode[]).splice(idx, 1, newLayout);
        }

        newLayout.parent = focused.parent;
        //newLayout.children = focused.children;
        focused.parent = newLayout;

        if (isDown) {
          (newLayout.children as LayoutNode[]).push(focused);
          (newLayout.children as LayoutNode[]).push(newChild);
        } else {
          (newLayout.children as LayoutNode[]).splice(0, 0, focused);
          (newLayout.children as LayoutNode[]).splice(0, 0, newChild);
        }

        newChild.parent = newLayout;
        setNextId((n) => n + 1);
        setLayoutNodes((n) => ({ [newLayout.id]: newLayout, ...n }));
      }
      setLayoutNodes((n) => ({ ...n }));
    }
  });

  useEffect(() => {
    setLayout(Object.values(layoutNodes));
  }, [layoutNodes, setLayout]);

  const renderLayout = (segment: LayoutNode[]) => {
    const nodes = [];
    for (const node of segment) {
      if (typeof node.children === "string") {
        nodes.push(
          <box key={node.id} flexDirection={node.type} flexGrow={1}>
            <text fg={node.id === focusedId ? "blue" : "white"}>
              {node.children}
            </text>
          </box>,
        );
      } else {
        nodes.push(
          <box key={node.id} flexDirection={node.type} flexGrow={1}>
            {renderLayout(node.children)}
          </box>,
        );
      }
    }
    return nodes;
  };
  return (
    <box flexDirection="row" zIndex={1}>
      <Menu
        title="File"
        items={[
          { key: "new", label: "New File" },
          { key: "save", label: "Save" },
        ]}
        onSelect={(item) => {
          console.log(item.key);
        }}
      />

      <Tabs
        tabs={[
          {
            key: "general",
            label: "General",
            content: <text>General settings.</text>,
          },
          {
            key: "appearance",
            label: "Appearance",
            content: <text>Theme config.</text>,
          },
        ]}
      />

      <CommandPalette
        isOpen={paletteOpen}
        onClose={() => {
          setPaletteOpen(false);
        }}
        commands={keymap.getCommandEntries().map((c) => ({
          id: c.command.name.substring(1),
          label: c.command.name.substring(1),
          onSelect: () => {
            keymap.dispatchCommand(c.command.name);
          },
        }))}
      />

      {renderLayout(layout.length > 0 ? [layout[0]!] : [])}
    </box>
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
    <StrictMode>
      <KeymapProvider keymap={keymap}>
        <QueryClientProvider client={queryClient}>
          <CommandContext value={commandProps}>
            <App />
          </CommandContext>
        </QueryClientProvider>
      </KeymapProvider>
    </StrictMode>,
  );
};

const runCli = () => {
  const props: CommandProps = {
    managementClient: new ManagementClient(),
  };
  const program = new Command();
  program.action(runTui);
  const namespaceMap: Record<string, Command> = {};
  for (const command of commands) {
    let parentCommand = program;
    if (command.namespace) {
      if (!(command.namespace in namespaceMap)) {
        namespaceMap[command.namespace] = program.command(command.namespace);
      }
      parentCommand = namespaceMap[command.namespace]!;
    }
    const newCommand = parentCommand.command(command.name);
    newCommand.action(() => {
      command.action(props);
    });
  }
  program.parse();
};

runCli();
