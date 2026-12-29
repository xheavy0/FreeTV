import React from "react";
import { useLogo } from "./logo";

/** Stands before the video until it has a picture: the colours of the channel. */
export default function Ambient({ channel, clear }) {
  const logo = useLogo(channel);
  return (
    <div className={`ambient${clear ? " clear" : ""}`} style={{ "--tint": logo.tint }} aria-hidden="true">
      {logo.src && <img key={logo.src} src={logo.src} alt="" />}
    </div>
  );
}
