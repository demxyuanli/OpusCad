import type { DesignFigureId, DesignFigureText } from "../types";
import ArchitectureFigure from "./ArchitectureFigure";
import CapabilityFigure from "./CapabilityFigure";
import HeroFigure from "./HeroFigure";
import LayoutFigure from "./LayoutFigure";
import LoopFigure from "./LoopFigure";
import RoadmapFigure from "./RoadmapFigure";
import TrustFigure from "./TrustFigure";
import TurnFigure from "./TurnFigure";

export function DesignFigure({ id, text }: { id: DesignFigureId; text: DesignFigureText }) {
  switch (id) {
    case "hero":
      return <HeroFigure text={text.hero} />;
    case "layout":
      return <LayoutFigure text={text.layout} />;
    case "loop":
      return <LoopFigure text={text.loop} />;
    case "turn":
      return <TurnFigure text={text.turn} />;
    case "capability":
      return <CapabilityFigure text={text.capability} />;
    case "architecture":
      return <ArchitectureFigure text={text.architecture} />;
    case "trust":
      return <TrustFigure text={text.trust} />;
    case "roadmap":
      return <RoadmapFigure text={text.roadmap} />;
    default:
      return null;
  }
}
