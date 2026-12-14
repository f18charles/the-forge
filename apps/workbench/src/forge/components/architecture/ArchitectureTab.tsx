import RunOrderStrip from "./RunOrderStrip";
import ContextFileList from "./ContextFileList";
import ArchitectureDiagram from "./ArchitectureDiagram";
import ContextFileEditor from "./ContextFileEditor";

export default function ArchitectureTab() {
  return (
    <div className="flex flex-col h-full min-h-0">
      <RunOrderStrip />
      <div className="flex flex-1 min-h-0">
        <ContextFileList />
        <div className="flex flex-col flex-1 min-w-0">
          <ArchitectureDiagram />
          <ContextFileEditor />
        </div>
      </div>
    </div>
  );
}