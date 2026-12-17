import { useApp } from "./store/AppContext";
import { AppShell } from "./components/layout/AppShell";
import { Toaster } from "./components/ui/Toast";
import { UnlockScreen } from "./components/UnlockScreen";
import { OverviewScreen } from "./components/screens/OverviewScreen";
import { ItemsScreen } from "./components/screens/ItemsScreen";
import { DetailsScreen } from "./components/screens/DetailsScreen";
import { EditItemScreen } from "./components/screens/EditItemScreen";
import { GeneratorScreen } from "./components/screens/GeneratorScreen";
import { AuditScreen } from "./components/screens/AuditScreen";
import { HistoryScreen } from "./components/screens/HistoryScreen";
import { SettingsScreen } from "./components/screens/SettingsScreen";

function Screen() {
  const { route } = useApp();
  switch (route) {
    case "overview":
      return <OverviewScreen />;
    case "items":
      return <ItemsScreen filter="all" />;
    case "favorites":
      return <ItemsScreen filter="favorites" />;
    case "recent":
      return <ItemsScreen filter="recent" />;
    case "details":
      return <DetailsScreen />;
    case "edit":
    case "new":
      return <EditItemScreen />;
    case "generator":
      return <GeneratorScreen />;
    case "audit":
      return <AuditScreen />;
    case "history":
      return <HistoryScreen />;
    case "settings":
      return <SettingsScreen />;
    default:
      return <ItemsScreen filter="all" />;
  }
}

export default function App() {
  const { locked } = useApp();
  return (
    <div className="h-full w-full">
      {locked ? <UnlockScreen /> : <AppShell><Screen /></AppShell>}
      <Toaster />
    </div>
  );
}