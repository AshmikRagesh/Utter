import React from "react";
import { Composition } from "remotion";
import { Promo } from "./Promo";
import { Board } from "./Board";
import { Promo24, DURATION } from "./Promo24";
import { Launch, DURATION as LAUNCH_DURATION } from "./Launch";

export const Root: React.FC = () => (
  <>
    <Composition id="Promo" component={Promo} durationInFrames={720} fps={60} width={1920} height={1080} />
    <Composition id="Promo24" component={Promo24} durationInFrames={DURATION} fps={60} width={1920} height={1080} />
    <Composition id="Launch" component={Launch} durationInFrames={LAUNCH_DURATION} fps={60} width={1920} height={1080} />
    <Composition id="Board" component={Board} durationInFrames={1} fps={60} width={1920} height={1080} defaultProps={{ frame: 1 }} />
  </>
);
