// Zero-dependency crisp SVG charts for OrbitMoney

window.OrbitCharts = (function () {
  const PALETTE = [
    '#0f766e', '#2563eb', '#d97706', '#dc2626',
    '#059669', '#0284c7', '#ca8a04', '#475569'
  ];

  function fmtK(cents) {
    const dollars = cents / 100;
    if (Math.abs(dollars) >= 1000) {
      return '$' + (dollars / 1000).toFixed(1) + 'k';
    }
    return '$' + Math.round(dollars);
  }

  function fmtMoney(cents) {
    const sign = cents < 0 ? '-' : '';
    const abs = Math.abs(cents) / 100;
    return sign + '$' + abs.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  }

  function renderCategoryDonut(items, totalCents) {
    if (!items || !items.length || totalCents <= 0) {
      return '<div class="empty-state">No spending recorded for this month yet.</div>';
    }
    const top = items.slice(0, 7);
    const radius = 68;
    const stroke = 20;
    const cx = 90, cy = 90;
    const circ = 2 * Math.PI * radius;
    let offset = 0;

    const slices = top.map((item, idx) => {
      const frac = Math.max(0.005, item.amount_cents / totalCents);
      const len = frac * circ;
      const color = PALETTE[idx % PALETTE.length];
      const svg = `<circle cx="${cx}" cy="${cy}" r="${radius}" fill="none" stroke="${color}" stroke-width="${stroke}"
        stroke-dasharray="${len.toFixed(2)} ${(circ - len).toFixed(2)}"
        stroke-dashoffset="${(-offset).toFixed(2)}" transform="rotate(-90 ${cx} ${cy})">
        <title>${item.category}: ${fmtMoney(item.amount_cents)} (${item.pct}%)</title>
      </circle>`;
      offset += len;
      return svg;
    }).join('');

    const legend = top.map((item, idx) => {
      const color = PALETTE[idx % PALETTE.length];
      return `
        <div class="legend-row">
          <div class="legend-left">
            <span class="legend-dot" style="background:${color}"></span>
            <span>${escapeHtml(item.category)}</span>
          </div>
          <span class="mono"><strong>${fmtMoney(item.amount_cents)}</strong> <span class="muted">(${item.pct}%)</span></span>
        </div>
      `;
    }).join('');

    return `
      <div class="donut-wrap">
        <svg viewBox="0 0 180 180" width="180" height="180" role="img" aria-label="Monthly spending by category">
          <circle cx="${cx}" cy="${cy}" r="${radius}" fill="none" stroke="var(--border)" stroke-width="${stroke}"/>
          ${slices}
          <text x="${cx}" y="${cy - 4}" text-anchor="middle" fill="var(--text-muted)" font-size="11" font-weight="600">SPENT</text>
          <text x="${cx}" y="${cy + 16}" text-anchor="middle" fill="var(--text)" font-size="16" font-weight="700" font-family="var(--font-mono)">${fmtK(totalCents)}</text>
        </svg>
        <div class="legend-list">${legend}</div>
      </div>
    `;
  }

  function renderCashFlowBars(points) {
    if (!points || !points.length) {
      return '<div class="empty-state">Not enough history yet.</div>';
    }
    const w = 520, h = 210, padL = 48, padR = 16, padT = 16, padB = 30;
    const plotW = w - padL - padR;
    const plotH = h - padT - padB;
    const maxVal = Math.max(10000, ...points.flatMap(p => [p.income_cents, p.spend_cents])) * 1.12;

    const gridLines = [0, 0.25, 0.5, 0.75, 1].map(t => {
      const y = padT + plotH * (1 - t);
      const val = Math.round(maxVal * t);
      return `
        <line x1="${padL}" y1="${y}" x2="${w - padR}" y2="${y}" stroke="var(--border)" stroke-dasharray="${t === 0 ? '' : '3 3'}"/>
        <text x="${padL - 8}" y="${y + 4}" text-anchor="end" fill="var(--text-muted)" font-size="10.5" font-family="var(--font-mono)">${fmtK(val)}</text>
      `;
    }).join('');

    const groupW = plotW / points.length;
    const barW = Math.min(22, groupW * 0.3);

    const bars = points.map((p, i) => {
      const cx = padL + groupW * i + groupW / 2;
      const incH = (p.income_cents / maxVal) * plotH;
      const spdH = (p.spend_cents / maxVal) * plotH;
      return `
        <g>
          <rect x="${(cx - barW - 2).toFixed(1)}" y="${(padT + plotH - incH).toFixed(1)}" width="${barW.toFixed(1)}" height="${Math.max(2, incH).toFixed(1)}" rx="4" fill="#0f766e">
            <title>${p.label} Income: ${fmtMoney(p.income_cents)}</title>
          </rect>
          <rect x="${(cx + 2).toFixed(1)}" y="${(padT + plotH - spdH).toFixed(1)}" width="${barW.toFixed(1)}" height="${Math.max(2, spdH).toFixed(1)}" rx="4" fill="#d97706" opacity="0.88">
            <title>${p.label} Spending: ${fmtMoney(p.spend_cents)} (Net: ${fmtMoney(p.net_cents)})</title>
          </rect>
          <text x="${cx.toFixed(1)}" y="${h - 8}" text-anchor="middle" fill="var(--text-secondary)" font-size="11.5" font-weight="600">${p.label}</text>
        </g>
      `;
    }).join('');

    return `
      <div class="chart-box">
        <svg viewBox="0 0 ${w} ${h}" width="100%" height="${h}" role="img" aria-label="6 month income versus spending chart">
          ${gridLines}
          ${bars}
        </svg>
        <div style="display:flex;gap:16px;justify-content:flex-end;font-size:12px;color:var(--text-secondary);margin-top:4px;">
          <span style="display:inline-flex;align-items:center;gap:6px;"><span class="legend-dot" style="background:#0f766e"></span>Income</span>
          <span style="display:inline-flex;align-items:center;gap:6px;"><span class="legend-dot" style="background:#d97706"></span>Spending</span>
        </div>
      </div>
    `;
  }

  function renderLineChart(points, valueKey, labelKey, strokeColor, thresholdCents) {
    if (!points || points.length < 2) {
      return '<div class="empty-state">Add accounts or recurring bills to project balance trends.</div>';
    }
    const w = 640, h = 210, padL = 56, padR = 18, padT = 18, padB = 30;
    const plotW = w - padL - padR;
    const plotH = h - padT - padB;
    const vals = points.map(p => p[valueKey]);
    let minV = Math.min(...vals);
    let maxV = Math.max(...vals);
    if (typeof thresholdCents === 'number') {
      minV = Math.min(minV, thresholdCents);
      maxV = Math.max(maxV, thresholdCents);
    }
    const span = Math.max(10000, maxV - minV);
    minV -= span * 0.1;
    maxV += span * 0.1;

    const toX = (i) => padL + (i / (points.length - 1)) * plotW;
    const toY = (v) => padT + plotH - ((v - minV) / (maxV - minV)) * plotH;

    const grid = [0, 0.5, 1].map(t => {
      const v = minV + (maxV - minV) * t;
      const y = toY(v);
      return `
        <line x1="${padL}" y1="${y.toFixed(1)}" x2="${w - padR}" y2="${y.toFixed(1)}" stroke="var(--border)" stroke-dasharray="3 3"/>
        <text x="${padL - 8}" y="${(y + 4).toFixed(1)}" text-anchor="end" fill="var(--text-muted)" font-size="10.5" font-family="var(--font-mono)">${fmtK(v)}</text>
      `;
    }).join('');

    let threshLine = '';
    if (typeof thresholdCents === 'number') {
      const ty = toY(thresholdCents);
      threshLine = `
        <line x1="${padL}" y1="${ty.toFixed(1)}" x2="${w - padR}" y2="${ty.toFixed(1)}" stroke="#dc2626" stroke-width="1.2" stroke-dasharray="5 4" opacity="0.7"/>
        <text x="${w - padR}" y="${(ty - 4).toFixed(1)}" text-anchor="end" fill="#dc2626" font-size="10" font-weight="600">Low Balance Threshold (${fmtK(thresholdCents)})</text>
      `;
    }

    const linePts = points.map((p, i) => `${toX(i).toFixed(1)},${toY(p[valueKey]).toFixed(1)}`).join(' ');
    const areaPts = `${toX(0).toFixed(1)},${(padT + plotH).toFixed(1)} ${linePts} ${toX(points.length - 1).toFixed(1)},${(padT + plotH).toFixed(1)}`;

    const step = Math.max(1, Math.floor(points.length / 6));
    const xLabels = points.map((p, i) => {
      if (i % step !== 0 && i !== points.length - 1) return '';
      const txt = String(p[labelKey]).slice(5) || String(p[labelKey]);
      return `<text x="${toX(i).toFixed(1)}" y="${h - 8}" text-anchor="middle" fill="var(--text-muted)" font-size="10.5" font-family="var(--font-mono)">${p[labelKey].length <= 4 ? p[labelKey] : txt}</text>`;
    }).join('');

    const dots = points.length <= 12
      ? points.map((p, i) => `<circle cx="${toX(i).toFixed(1)}" cy="${toY(p[valueKey]).toFixed(1)}" r="4" fill="${strokeColor}" stroke="var(--surface)" stroke-width="2"><title>${p[labelKey]}: ${fmtMoney(p[valueKey])}</title></circle>`).join('')
      : '';

    const gradId = 'grad-' + Math.random().toString(36).slice(2, 8);
    return `
      <div class="chart-box">
        <svg viewBox="0 0 ${w} ${h}" width="100%" height="${h}" role="img" aria-label="Trend line chart">
          <defs>
            <linearGradient id="${gradId}" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="${strokeColor}" stop-opacity="0.22"/>
              <stop offset="100%" stop-color="${strokeColor}" stop-opacity="0.01"/>
            </linearGradient>
          </defs>
          ${grid}
          ${threshLine}
          <polygon points="${areaPts}" fill="url(#${gradId})"/>
          <polyline points="${linePts}" fill="none" stroke="${strokeColor}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"/>
          ${dots}
          ${xLabels}
        </svg>
      </div>
    `;
  }

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  }

  return { renderCategoryDonut, renderCashFlowBars, renderLineChart, fmtMoney };
})();
