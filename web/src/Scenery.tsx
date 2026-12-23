/** An original sketch of the ferry crossing from the example statement. */
export function Scenery() {
  return (
    <svg
      className="scenery"
      viewBox="0 0 500 188"
      preserveAspectRatio="xMaxYMid slice"
      fill="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="evening" x1="0" x2="0" y1="0" y2="1">
          <stop stopColor="#305b52" />
          <stop offset="1" stopColor="#78a482" />
        </linearGradient>
        <linearGradient id="shade">
          <stop stopColor="#173d37" />
          <stop offset=".58" stopColor="#173d37" stopOpacity="0" />
        </linearGradient>
        <path
          id="pine"
          d="M0 0l-5 12h3l-6 10h4l-6 10h20L4 22h4L2 12h3z"
          fill="#143732"
        />
      </defs>
      <path fill="url(#evening)" d="M0 0h500v188H0z" />
      <circle cx="360" cy="78" r="38" fill="#f2b865" />
      <g stroke="#d9e0b3" opacity=".4">
        <path d="M216 40h52m-23 6h38m96-15h43m-6-5h24M183 69h42m207-14h76" />
      </g>
      <path
        fill="#96af87"
        d="M0 95 120 43l15 11 13-4 47 27 54-28 15 3 45 28 18-6 25 11 49-27 33 20 33-20 33 21v65H0z"
      />
      <path
        fill="#d5d5aa"
        d="m216 66 33-17 15 3 25 16-31-8-7 5-4-8zM355 85l46-27 20 12-19-4-12 11-6-3z"
      />
      <path
        fill="#5b8977"
        d="M0 72 139 29l45 30 19-9 27 34 41-13 30 21 65 13 55-20 23-22 56-29v103H0z"
      />
      <path
        fill="#34695d"
        d="M0 36 105 15l38 28 31 23 29 8 17 23 51 9 33 21H0zM500 41l-27 4-39 45-37 8-33 13-63 13h199z"
      />
      <path fill="#91b2a1" d="M0 119h500v69H0z" />
      <path
        fill="#f1cc85"
        d="M346 119h36l-6 3h-34zm-12 6h38l8 2h-45zm15 6h29l-4 2h-26zm-9 6h23l4 2h-33zm17 6h28l-18 2zm-22 5h27l-2 2h-29z"
      />
      <path
        fill="#477869"
        d="M0 119h291l-22 7h-15l25 4-13 6-95 20L0 177zM500 119h-92l17 6h75z"
      />
      <path
        fill="#1c5049"
        d="M500 86l-17 2-15 7-25 7-12 12-40 11h109zM0 71l158 12 37 28 36 5 33 11H0z"
      />
      <path
        stroke="#c4d6b9"
        strokeWidth="1.5"
        d="M285 125h35m-77 17h36m122-6h36m-21 4h45m-206 19h67m-35 6h43m55 5h47m-203 6h54m31-28h20m39-19h13m-157 3h59m90 21h31"
      />
      <g fill="#193f39">
        <path d="M300 141h38l-9 5h-24zM309 135h16v6h-16z" />
        <path d="M314 132h6v3h-6zm-2-7h1v10h-1z" />
        <path fill="#edcb85" d="M312 137h4v2h-4zm7 0h4v2h-4z" />
      </g>
      <path stroke="#f2ead0" d="M280 146h22m-32 3h49" />
      <path fill="#143732" d="m500 125-25 13-16 10-28 10-18 9-76 21h163z" />
      {[
        [475, 70, 2.5],
        [493, 50, 3],
        [449, 115, 1.5],
        [431, 130, 1],
        [415, 141, 0.8],
        [468, 109, 1.3],
        [189, 99, 1.9],
        [164, 67, 3],
        [210, 124, 1.2],
        [145, 67, 3.3],
        [113, 70, 3.7],
      ].map(([x, y, s]) => (
        <use
          key={x}
          href="#pine"
          transform={`translate(${x},${y}) scale(${s})`}
        />
      ))}
      <path d="M0 98l89 29 88 5 46 23 89 33H0z" fill="#173d37" />
      <path d="M0 0h500v188H0z" fill="url(#shade)" />
      <g stroke="#e9e6c3" fill="none" strokeLinecap="round" strokeWidth="1.8">
        <path d="M290 29q5-3 10 2 3-7 10-6M318 17q3-1 7 2 2-4 7-4M319 40q3-1 6 1 2-4 6-5" />
      </g>
    </svg>
  );
}

export function Mark() {
  return (
    <svg className="mark" viewBox="0 0 48 48" fill="none" aria-hidden="true">
      <path
        d="M4 38 19 7l8 17 5-10 12 24H4Z"
        stroke="currentColor"
        strokeWidth="2.4"
      />
      <path
        d="m9 38 10-22 10 22M14 38l5-11 5 11M29 30l3-7 7 15"
        stroke="currentColor"
        strokeWidth="2"
      />
    </svg>
  );
}
