import React from "react";
import { categoryName, categoryOf } from "./channels";
import { Logo } from "./Card.jsx";
import { over } from "./guide";
import { useLogo } from "./logo";
import { countryName, tr } from "./words";

/** How far a programme is. */
export function Over({ programme }) {
  const part = programme && over(programme);
  return part == null ? null : (
    <i className="over" aria-hidden="true">
      <i style={{ width: `${Math.round(part * 100)}%` }} />
    </i>
  );
}

function Line({ channel, programme, on, watch }) {
  const logo = useLogo(channel);
  const about = [channel.categories[0] && categoryName(categoryOf(channel.categories[0])), channel.country && countryName(channel.country)].filter(Boolean).join(" · ");
  return (
    <button type="button" className="now-line" data-card aria-current={on || undefined} onClick={watch}>
      <span className={`now-logo${logo.pale ? " pale" : ""}`} style={{ "--ground": logo.ground }}>
        <Logo logo={logo} name={channel.name} />
      </span>
      <span className="now-words">
        <span>{programme ? programme.title : channel.name}</span>
        <small>{programme ? channel.name : about}</small>
        <Over programme={programme} />
      </span>
    </button>
  );
}

/** The user's own channels beside the large picture, with what they show now. */
export default function Now({ list, guide, hero, watch }) {
  return (
    <section className="glass now" aria-label={tr("Your channels")}>
      <h2>{tr("Your channels")}</h2>
      <div>
        {list.map((c) => (
          <Line key={c.id} channel={c} programme={guide[c.id]} on={hero?.id === c.id} watch={() => watch(c, list)} />
        ))}
      </div>
    </section>
  );
}
