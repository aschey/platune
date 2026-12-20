import { CommandContext } from "@/commandContext";
import { use, useContext } from "react";
import {
  QueryClient,
  QueryClientProvider,
  useQuery,
} from "@tanstack/react-query";

export const Folders = () => {
  const commandProps = useContext(CommandContext);

  const { isPending, error, data } = useQuery({
    queryKey: ["folders"],
    queryFn: async () => {
      return await commandProps.managementClient.getAllFolders();
    },
  });

  if (isPending) return <text>"Loading..."</text>;

  if (error) return <text>"An error has occurred: " + error.message</text>;
  return (
    <box flexDirection="column">
      {data?.map((f) => (
        <text key={f}>{f}</text>
      ))}
    </box>
  );
};
