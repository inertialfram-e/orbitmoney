// OrbitMoney — Single-page application client (Zero dependencies)

(function () {
  const CATEGORIES = [
    'Subscriptions', 'Bills & Utilities', 'Housing', 'Groceries', 'Dining',
    'Shopping', 'Transport & Travel', 'Health & Fitness', 'Insurance', 'Income', 'Uncategorized'
  ];

  const VIEW_META = {
    overview: ['Overview', 'Your net worth, cash flow, recurring bills, and price-hike radar — 100% local.'],
    subscriptions: ['Subscriptions & Bills', 'Auto-detected recurring charges, price hikes, and overlapping plans.'],
    calendar: ['Bills Calendar & Cash Flow', 'Upcoming bill dates and 60-day projected checking balance.'],
    'cancel-hub': ['Cancel & Negotiate Hub', 'Direct cancellation guides, email/letter generators, and bill negotiation scripts.'],
    transactions: ['Transactions & Import', 'Search, recategorize, or import CSV/OFX/QFX bank statements.'],
    budgets: ['Budgets & Auto-Rules', 'Monthly category pacing bars and automated merchant categorization rules.'],
    networth: ['Net Worth & Goals', 'Track assets, liabilities, balances, and target savings milestones.'],
    sync: ['Bank Sync & Settings', 'Configure optional SimpleFIN Bridge or Plaid sync, alerts, and local data.']
  };

  const state = {
    view: 'overview',
    accounts: [],
    subFilter: 'all',
    calendarMonth: new Date().toISOString().slice(0, 7),
    txSearch: '',
    txCategory: 'All',
    txAccount: 'All',
    prefillScript: null,
    lowBalanceThresholdCents: 100000
  };

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, c => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
    }[c]));
  }

  function fmtMoney(cents, showPlus = false) {
    const sign = cents < 0 ? '-' : (showPlus && cents > 0 ? '+' : '');
    const abs = Math.abs(cents || 0) / 100;
    return sign + '$' + abs.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  }

  function fmtWhole(cents) {
    const sign = cents < 0 ? '-' : '';
    const abs = Math.round(Math.abs(cents || 0) / 100);
    return sign + '$' + abs.toLocaleString('en-US');
  }

  function toast(msg, isError = false) {
    const el = document.createElement('div');
    el.className = 'toast' + (isError ? ' error' : '');
    el.textContent = msg;
    $('#toast-container').appendChild(el);
    setTimeout(() => el.remove(), 3600);
  }

  async function api(path, opts = {}) {
    const res = await fetch(path, {
      headers: { 'Content-Type': 'application/json', ...(opts.headers || {}) },
      ...opts
    });
    const text = await res.text();
    let data = {};
    try { data = text ? JSON.parse(text) : {}; } catch (_) { data = { error: text }; }
    if (!res.ok) {
      throw new Error(data.error || `Request failed (${res.status})`);
    }
    return data;
  }

  // Theme management
  function initTheme() {
    const saved = localStorage.getItem('orbitmoney-theme');
    const dark = saved ? saved === 'dark' : window.matchMedia('(prefers-color-scheme: dark)').matches;
    applyTheme(dark);
  }

  function applyTheme(dark) {
    document.documentElement.setAttribute('data-theme', dark ? 'dark' : 'light');
    $('#theme-icon').textContent = dark ? '☀' : '☾';
    $('#theme-label').textContent = dark ? 'Light Mode' : 'Dark Mode';
    localStorage.setItem('orbitmoney-theme', dark ? 'dark' : 'light');
  }

  // Modal helpers with native light-dismiss on backdrop click
  function openModal(id) {
    const dlg = document.getElementById(id);
    if (dlg && typeof dlg.showModal === 'function') dlg.showModal();
  }

  function closeModal(id) {
    const dlg = document.getElementById(id);
    if (dlg && dlg.open) dlg.close();
  }

  async function refreshAccountsCache() {
    const data = await api('/api/accounts');
    state.accounts = data.accounts || [];
    const opts = state.accounts.map(a => `<option value="${esc(a.id)}">${esc(a.name)} (${esc(a.institution)})</option>`).join('');
    const fallback = '<option value="">Default Imported Account</option>';
    $('#import-account').innerHTML = opts || fallback;
    $('#tx-account').innerHTML = opts || fallback;
  }

  async function updateSidebarBadges() {
    try {
      const rec = await api('/api/recurring');
      const badge = $('#badge-hikes');
      if (rec.price_hike_count > 0) {
        badge.textContent = rec.price_hike_count;
        badge.hidden = false;
      } else {
        badge.hidden = true;
      }
      $('#sidebar-savings-val').textContent = fmtWhole(rec.total_saved_annual_cents || 0) + '/yr';
    } catch (_) {}
  }

  async function navigate(view) {
    state.view = view;
    $$('.nav-item').forEach(btn => btn.classList.toggle('active', btn.dataset.view === view));
    const [title, sub] = VIEW_META[view] || ['OrbitMoney', ''];
    $('#page-title').textContent = title;
    $('#page-subtitle').textContent = sub;
    $('#sidebar').classList.remove('open');

    const root = $('#view-root');
    root.innerHTML = '<div class="loading-state">Loading…</div>';

    try {
      await refreshAccountsCache();
      await updateSidebarBadges();
      if (view === 'overview') await renderOverview(root);
      else if (view === 'subscriptions') await renderSubscriptions(root);
      else if (view === 'calendar') await renderCalendar(root);
      else if (view === 'cancel-hub') await renderCancelHub(root);
      else if (view === 'transactions') await renderTransactions(root);
      else if (view === 'budgets') await renderBudgets(root);
      else if (view === 'networth') await renderNetWorth(root);
      else if (view === 'sync') await renderSyncSettings(root);
    } catch (err) {
      root.innerHTML = `<div class="card"><p class="muted">Failed to load view: ${esc(err.message)}</p></div>`;
    }
  }

  // ==================== 1. OVERVIEW ====================
  async function renderOverview(root) {
    const d = await api('/api/dashboard');

    if (!d.has_data) {
      root.innerHTML = `
        <div class="card" style="text-align:center;padding:48px 24px;">
          <h2 style="margin:0 0 8px;">Welcome to OrbitMoney</h2>
          <p class="muted" style="max-width:480px;margin:0 auto 20px;">
            Your database is currently empty. Import a CSV/OFX bank statement, add an account manually, or load our realistic 6-month demo dataset to explore every feature.
          </p>
          <div style="display:flex;gap:10px;justify-content:center;flex-wrap:wrap;">
            <button class="btn-primary" id="btn-empty-demo">Load 6-Month Demo Dataset</button>
            <button class="btn-secondary" id="btn-empty-import">Import CSV / OFX Statement</button>
          </div>
        </div>`;
      $('#btn-empty-demo').onclick = async () => {
        await api('/api/demo/load', { method: 'POST' });
        toast('Demo dataset loaded!');
        navigate('overview');
      };
      $('#btn-empty-import').onclick = () => openModal('modal-import');
      return;
    }

    const alertsHtml = d.alerts.length
      ? `<div class="card">
          <div class="card-head">
            <div>
              <h2 class="card-title">Smart Radar Alerts (${d.alerts.length})</h2>
              <p class="card-sub">Detected price hikes, overlapping subscriptions, and unusual charges</p>
            </div>
            <button class="btn-ghost btn-sm" id="btn-ov-subs">Manage All Subscriptions →</button>
          </div>
          <div class="alerts-strip">
            ${d.alerts.map(a => `
              <div class="alert-row sev-${esc(a.severity)}">
                <div>
                  <div class="alert-title">${esc(a.title)}</div>
                  <div class="alert-detail">${esc(a.detail)}</div>
                </div>
                ${a.action_label ? `<button class="btn-secondary btn-sm" data-alert-kind="${esc(a.kind)}" data-alert-target="${esc(a.target_id || '')}">${esc(a.action_label)}</button>` : ''}
              </div>
            `).join('')}
          </div>
        </div>`
      : '';

    const upcomingHtml = d.upcoming_bills.length
      ? d.upcoming_bills.map(b => `
          <tr>
            <td><strong>${esc(b.merchant)}</strong><div class="small muted">${esc(b.category)}</div></td>
            <td class="mono small nowrap">${esc(b.next_expected_date)}</td>
            <td class="text-right mono nowrap"><strong>${fmtMoney(b.last_amount_cents)}</strong></td>
          </tr>
        `).join('')
      : '<tr><td colspan="3" class="muted">No upcoming bills detected yet.</td></tr>';

    const recentHtml = d.recent_transactions.map(t => `
      <tr>
        <td class="mono small muted nowrap">${esc(t.date)}</td>
        <td>
          <strong>${esc(t.merchant)}</strong>
          ${t.is_recurring ? '<span class="badge badge-accent" style="margin-left:6px;">Recurring</span>' : ''}
        </td>
        <td><span class="badge badge-neutral">${esc(t.category)}</span></td>
        <td class="text-right mono nowrap ${t.amount_cents >= 0 ? 'amt-pos' : 'amt-neg'}">${fmtMoney(t.amount_cents, true)}</td>
      </tr>
    `).join('');

    root.innerHTML = `
      <section class="kpi-grid">
        <div class="kpi-card">
          <div class="kpi-label">Net Worth</div>
          <div class="kpi-value mono">${fmtWhole(d.net_worth_cents)}</div>
          <div class="kpi-meta mono">Assets ${fmtWhole(d.assets_cents)} · Debt ${fmtWhole(d.liabilities_cents)}</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">${esc(d.month_label)} Cash Flow</div>
          <div class="kpi-value mono ${d.month_net_cents >= 0 ? 'amt-pos' : ''}">${fmtWhole(d.month_net_cents)}</div>
          <div class="kpi-meta mono">In ${fmtWhole(d.month_income_cents)} · Out ${fmtWhole(d.month_spend_cents)}</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Recurring Subscriptions &amp; Bills</div>
          <div class="kpi-value mono">${fmtWhole(d.monthly_recurring_cents)}<span class="small muted">/mo</span></div>
          <div class="kpi-meta mono">${d.active_subscriptions_count} active · ${fmtWhole(d.annual_recurring_cents)}/yr</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Annual Savings Realized</div>
          <div class="kpi-value mono amt-pos">${fmtWhole(d.total_saved_annual_cents)}<span class="small muted">/yr</span></div>
          <div class="kpi-meta">From canceled &amp; negotiated bills</div>
        </div>
      </section>

      ${alertsHtml}

      <section class="grid-asymmetric">
        <div class="card">
          <div class="card-head">
            <div>
              <h2 class="card-title">6-Month Income vs. Spending</h2>
              <p class="card-sub">Monthly cash flow trend across all connected &amp; imported accounts</p>
            </div>
          </div>
          ${OrbitCharts.renderCashFlowBars(d.monthly_trend)}
        </div>
        <div class="card">
          <div class="card-head">
            <div>
              <h2 class="card-title">${esc(d.month_label)} Spending Breakdown</h2>
              <p class="card-sub">Top categories this month</p>
            </div>
          </div>
          ${OrbitCharts.renderCategoryDonut(d.category_breakdown, d.month_spend_cents)}
        </div>
      </section>

      <section class="grid-asymmetric">
        <div class="card">
          <div class="card-head">
            <h2 class="card-title">Recent Transactions</h2>
            <button class="btn-ghost btn-sm" id="btn-ov-txs">View Full Ledger →</button>
          </div>
          <div class="table-wrap">
            <table>
              <thead><tr><th>Date</th><th>Merchant</th><th>Category</th><th class="text-right">Amount</th></tr></thead>
              <tbody>${recentHtml}</tbody>
            </table>
          </div>
        </div>
        <div class="card">
          <div class="card-head">
            <h2 class="card-title">Next Upcoming Bills</h2>
            <button class="btn-ghost btn-sm" id="btn-ov-cal">Calendar →</button>
          </div>
          <div class="table-wrap">
            <table>
              <thead><tr><th>Bill</th><th>Expected</th><th class="text-right">Amount</th></tr></thead>
              <tbody>${upcomingHtml}</tbody>
            </table>
          </div>
        </div>
      </section>
    `;

    $('#btn-ov-subs')?.addEventListener('click', () => navigate('subscriptions'));
    $('#btn-ov-txs')?.addEventListener('click', () => navigate('transactions'));
    $('#btn-ov-cal')?.addEventListener('click', () => navigate('calendar'));

    $$('[data-alert-kind]', root).forEach(btn => {
      btn.addEventListener('click', async () => {
        const kind = btn.dataset.alertKind;
        if (kind === 'price_hike') {
          const rec = await api('/api/recurring');
          const match = (rec.items || []).find(i => i.id === btn.dataset.alertTarget);
          if (match) {
            state.prefillScript = {
              provider_name: match.merchant,
              mode: match.category === 'Bills & Utilities' || match.category === 'Insurance' ? 'negotiate_phone' : 'cancel_email',
              current_monthly_cents: match.last_amount_cents,
              previous_monthly_cents: match.prev_amount_cents
            };
          }
          navigate('cancel-hub');
        } else if (kind === 'duplicate') {
          state.subFilter = 'duplicates';
          navigate('subscriptions');
        } else if (kind === 'low_balance') {
          navigate('calendar');
        } else {
          navigate('transactions');
        }
      });
    });
  }

  // ==================== 2. SUBSCRIPTIONS & BILLS ====================
  async function renderSubscriptions(root) {
    const data = await api('/api/recurring');
    const allItems = (data.items || []).filter(i => !i.is_income);

    const filtered = allItems.filter(item => {
      if (state.subFilter === 'active') return item.status === 'active';
      if (state.subFilter === 'hikes') return item.status === 'active' && item.price_hike_cents > 0;
      if (state.subFilter === 'duplicates') return item.status === 'active' && !!item.duplicate_group;
      if (state.subFilter === 'saved') return item.status === 'canceled' || item.status === 'negotiated';
      return true;
    });

    const rowsHtml = filtered.length
      ? filtered.map(item => {
          const statusBadge =
            item.status === 'canceled' ? '<span class="badge badge-green">Canceled</span>'
            : item.status === 'negotiated' ? '<span class="badge badge-blue">Negotiated</span>'
            : item.status === 'ignored' ? '<span class="badge badge-neutral">Ignored</span>'
            : '<span class="badge badge-accent">Active</span>';

          const hikeBadge = item.price_hike_cents > 0
            ? `<span class="badge badge-red">▲ +${fmtMoney(item.price_hike_cents)} (+${item.price_hike_pct}%)</span>`
            : '';
          const dupBadge = item.duplicate_group
            ? `<span class="badge badge-amber">Overlap: ${esc(item.duplicate_group)}</span>`
            : '';
          const savedNote = item.saved_annual_cents > 0
            ? `<div class="small amt-pos mono">Saving ${fmtWhole(item.saved_annual_cents)}/yr</div>`
            : '';

          return `
            <tr>
              <td>
                <strong>${esc(item.merchant)}</strong>
                <div style="display:flex;gap:6px;flex-wrap:wrap;margin-top:4px;">
                  <span class="badge badge-neutral">${esc(item.category)}</span>
                  ${hikeBadge}
                  ${dupBadge}
                </div>
              </td>
              <td class="small" style="text-transform:capitalize;">${esc(item.cadence)}<div class="muted">${item.occurrences} charges</div></td>
              <td class="mono">
                <strong>${fmtMoney(item.last_amount_cents)}</strong>
                ${item.price_hike_cents > 0 && item.prev_amount_cents ? `<div class="small muted">was ${fmtMoney(item.prev_amount_cents)}</div>` : ''}
              </td>
              <td class="mono">${fmtWhole(item.annual_cost_cents)}/yr${savedNote}</td>
              <td class="mono small">${esc(item.next_expected_date)}</td>
              <td>${statusBadge}</td>
              <td class="text-right">
                <div style="display:inline-flex;gap:5px;flex-wrap:wrap;justify-content:flex-end;">
                  <button class="btn-secondary btn-xs" data-sub-script="${esc(item.id)}">Cancel / Script</button>
                  ${item.status === 'active'
                    ? `<button class="btn-ghost btn-xs" data-sub-neg="${esc(item.id)}">Log Lower Rate</button>
                       <button class="btn-danger btn-xs" data-sub-cancel="${esc(item.id)}">Mark Canceled</button>`
                    : `<button class="btn-ghost btn-xs" data-sub-reactivate="${esc(item.id)}">Reactivate</button>`
                  }
                </div>
              </td>
            </tr>
          `;
        }).join('')
      : '<tr><td colspan="7" class="empty-state">No recurring items match this filter.</td></tr>';

    root.innerHTML = `
      <section class="kpi-grid">
        <div class="kpi-card">
          <div class="kpi-label">Monthly Recurring Burn</div>
          <div class="kpi-value mono">${fmtMoney(data.monthly_recurring_cents)}</div>
          <div class="kpi-meta mono">${fmtWhole(data.annual_recurring_cents)} projected annually</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Price Hikes Detected</div>
          <div class="kpi-value mono" style="color:var(--red);">${data.price_hike_count}</div>
          <div class="kpi-meta">Services that quietly raised rates</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Overlapping Services</div>
          <div class="kpi-value mono" style="color:var(--amber);">${allItems.filter(i => i.status === 'active' && i.duplicate_group).length}</div>
          <div class="kpi-meta">Multiple streaming / cloud plans</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Annual Savings Logged</div>
          <div class="kpi-value mono amt-pos">${fmtWhole(data.total_saved_annual_cents)}</div>
          <div class="kpi-meta">Canceled or negotiated down</div>
        </div>
      </section>

      <div class="card">
        <div class="card-head">
          <div class="pill-tabs" role="tablist">
            ${[
              ['all', `All (${allItems.length})`],
              ['active', 'Active'],
              ['hikes', `Price Hikes (${data.price_hike_count})`],
              ['duplicates', 'Overlapping'],
              ['saved', 'Canceled / Negotiated']
            ].map(([k, label]) => `<button class="pill-tab ${state.subFilter === k ? 'active' : ''}" data-sub-filter="${k}">${label}</button>`).join('')}
          </div>
          <button class="btn-secondary btn-sm" id="btn-rescan-recurring">↻ Re-Scan Transactions</button>
        </div>

        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Merchant &amp; Signals</th>
                <th>Cadence</th>
                <th>Latest Charge</th>
                <th>Annual Cost</th>
                <th>Next Bill</th>
                <th>Status</th>
                <th class="text-right">Actions</th>
              </tr>
            </thead>
            <tbody>${rowsHtml}</tbody>
          </table>
        </div>
      </div>
    `;

    $$('[data-sub-filter]', root).forEach(btn => {
      btn.onclick = () => {
        state.subFilter = btn.dataset.subFilter;
        renderSubscriptions(root);
      };
    });

    $('#btn-rescan-recurring').onclick = async () => {
      const r = await api('/api/recurring/detect', { method: 'POST' });
      toast(`Scanned transaction history — ${r.detected_count} recurring streams detected.`);
      renderSubscriptions(root);
      updateSidebarBadges();
    };

    $$('[data-sub-script]', root).forEach(btn => {
      btn.onclick = () => {
        const item = allItems.find(i => i.id === btn.dataset.subScript);
        if (item) {
          state.prefillScript = {
            provider_name: item.merchant,
            mode: item.category === 'Bills & Utilities' || item.category === 'Insurance' ? 'negotiate_phone' : 'cancel_email',
            current_monthly_cents: item.last_amount_cents,
            previous_monthly_cents: item.prev_amount_cents
          };
        }
        navigate('cancel-hub');
      };
    });

    $$('[data-sub-cancel]', root).forEach(btn => {
      btn.onclick = async () => {
        const item = allItems.find(i => i.id === btn.dataset.subCancel);
        await api(`/api/recurring/${item.id}`, {
          method: 'PATCH',
          body: JSON.stringify({ status: 'canceled', saved_annual_cents: item.annual_cost_cents })
        });
        toast(`Marked ${item.merchant} canceled — +${fmtWhole(item.annual_cost_cents)}/yr saved!`);
        renderSubscriptions(root);
        updateSidebarBadges();
      };
    });

    $$('[data-sub-reactivate]', root).forEach(btn => {
      btn.onclick = async () => {
        const id = btn.dataset.subReactivate;
        await api(`/api/recurring/${id}`, {
          method: 'PATCH',
          body: JSON.stringify({ status: 'active', saved_annual_cents: 0 })
        });
        toast('Subscription reactivated.');
        renderSubscriptions(root);
        updateSidebarBadges();
      };
    });

    $$('[data-sub-neg]', root).forEach(btn => {
      btn.onclick = () => {
        const item = allItems.find(i => i.id === btn.dataset.subNeg);
        if (!item) return;
        $('#neg-rec-id').value = item.id;
        $('#neg-summary').textContent = `${item.merchant} is currently ${fmtMoney(item.last_amount_cents)}/mo (${fmtWhole(item.annual_cost_cents)}/yr).`;
        const suggested = Math.max(0, ((item.last_amount_cents * 0.75) / 100)).toFixed(2);
        const input = $('#neg-new-monthly');
        input.value = suggested;
        input.dataset.oldCents = item.last_amount_cents;
        updateNegPreview();
        openModal('modal-negotiate');
      };
    });
  }

  function updateNegPreview() {
    const oldCents = Number($('#neg-new-monthly').dataset.oldCents || 0);
    const newCents = Math.round(Number($('#neg-new-monthly').value || 0) * 100);
    const annualSaved = Math.max(0, (oldCents - newCents) * 12);
    $('#neg-preview').textContent = `Annual savings to log: ${fmtMoney(annualSaved)}/year`;
  }

  // ==================== 3. BILLS CALENDAR & CASH FLOW ====================
  async function renderCalendar(root) {
    const [cal, cfg] = await Promise.all([
      api(`/api/calendar?month=${encodeURIComponent(state.calendarMonth)}`),
      api('/api/sync/config')
    ]);
    state.lowBalanceThresholdCents = cfg.low_balance_threshold_cents || 100000;

    const [yr, mo] = cal.month.split('-').map(Number);
    const firstWeekday = new Date(yr, mo - 1, 1).getDay();
    const todayStr = new Date().toISOString().slice(0, 10);

    const eventsByDate = {};
    for (const ev of (cal.events || [])) {
      (eventsByDate[ev.date] = eventsByDate[ev.date] || []).push(ev);
    }

    let cells = '';
    for (let i = 0; i < firstWeekday; i++) {
      cells += '<div class="cal-cell empty"></div>';
    }
    for (let d = 1; d <= cal.days_in_month; d++) {
      const ds = `${cal.month}-${String(d).padStart(2, '0')}`;
      const evs = eventsByDate[ds] || [];
      const pills = evs.map(e => `
        <div class="cal-pill ${e.is_income ? 'income' : 'bill'}" title="${esc(e.merchant)}: ${fmtMoney(e.amount_cents)}">
          <span class="cal-pill-name">${esc(e.merchant)}</span>
          <span class="mono">${e.is_income ? '+' : ''}${fmtWhole(e.amount_cents)}</span>
        </div>
      `).join('');
      cells += `
        <div class="cal-cell ${ds === todayStr ? 'today' : ''}">
          <div class="cal-day-num mono">${d}</div>
          ${pills}
        </div>
      `;
    }

    root.innerHTML = `
      <section class="kpi-grid">
        <div class="kpi-card">
          <div class="kpi-label">Checking Cash Today</div>
          <div class="kpi-value mono">${fmtMoney(cal.starting_cash_cents)}</div>
          <div class="kpi-meta">Starting balance for 60-day forecast</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">${esc(cal.month_label)} Scheduled Bills</div>
          <div class="kpi-value mono" style="color:var(--red);">${fmtMoney(cal.total_upcoming_bills_cents)}</div>
          <div class="kpi-meta">Auto-projected from recurring cadence</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">${esc(cal.month_label)} Expected Income</div>
          <div class="kpi-value mono amt-pos">${fmtMoney(cal.total_upcoming_income_cents)}</div>
          <div class="kpi-meta">Detected recurring payroll &amp; deposits</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">60-Day Projected Low Point</div>
          <div class="kpi-value mono ${cal.lowest_balance_cents < state.lowBalanceThresholdCents ? 'badge-red' : ''}" style="border-radius:6px;padding:0 4px;display:inline-block;">${fmtMoney(cal.lowest_balance_cents)}</div>
          <div class="kpi-meta mono">Occurs on ${esc(cal.lowest_balance_date)}</div>
        </div>
      </section>

      <div class="card">
        <div class="card-head">
          <div>
            <h2 class="card-title">60-Day Checking Balance Forecast</h2>
            <p class="card-sub">Projects your checking cash day-by-day using detected paychecks and upcoming recurring bills</p>
          </div>
        </div>
        ${OrbitCharts.renderLineChart(cal.forecast, 'projected_balance_cents', 'date', '#0f766e', state.lowBalanceThresholdCents)}
      </div>

      <div class="card">
        <div class="card-head">
          <div>
            <h2 class="card-title">${esc(cal.month_label)} Bills &amp; Paycheck Calendar</h2>
            <p class="card-sub">Red pills are upcoming bills &amp; subscriptions; green pills are expected paychecks</p>
          </div>
          <div style="display:flex;gap:8px;align-items:center;">
            <button class="btn-secondary btn-sm" id="btn-cal-prev">← Prev</button>
            <button class="btn-ghost btn-sm" id="btn-cal-today">Today</button>
            <button class="btn-secondary btn-sm" id="btn-cal-next">Next →</button>
          </div>
        </div>
        <div class="calendar-weekdays">
          <div>Sun</div><div>Mon</div><div>Tue</div><div>Wed</div><div>Thu</div><div>Fri</div><div>Sat</div>
        </div>
        <div class="calendar-grid">${cells}</div>
      </div>
    `;

    const shiftMonth = (delta) => {
      const dt = new Date(yr, mo - 1 + delta, 1);
      state.calendarMonth = `${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, '0')}`;
      renderCalendar(root);
    };
    $('#btn-cal-prev').onclick = () => shiftMonth(-1);
    $('#btn-cal-next').onclick = () => shiftMonth(1);
    $('#btn-cal-today').onclick = () => {
      state.calendarMonth = new Date().toISOString().slice(0, 7);
      renderCalendar(root);
    };
  }

  // ==================== 4. CANCEL & NEGOTIATE HUB ====================
  async function renderCancelHub(root) {
    const data = await api('/api/cancel-hub');
    const pre = state.prefillScript || {};
    state.prefillScript = null;

    const providerOpts = (data.providers || [])
      .map(p => `<option value="${esc(p.name)}" ${pre.provider_name === p.name ? 'selected' : ''}>${esc(p.name)} (${esc(p.category)})</option>`)
      .join('');

    root.innerHTML = `
      <section class="grid-asymmetric">
        <div class="card">
          <div class="card-head">
            <div>
              <h2 class="card-title">Cancellation Email, Letter &amp; Bill Negotiation Generator</h2>
              <p class="card-sub">Generate ready-to-send cancellation emails, certified gym letters, or retention phone scripts</p>
            </div>
          </div>
          <form id="form-script-gen" style="display:flex;flex-direction:column;gap:12px;">
            <div class="form-grid">
              <div class="form-row">
                <label for="sc-provider">Provider Name</label>
                <input type="text" id="sc-provider" list="provider-datalist" value="${esc(pre.provider_name || 'Comcast Xfinity')}" required />
                <datalist id="provider-datalist">${providerOpts}</datalist>
              </div>
              <div class="form-row">
                <label for="sc-mode">Template Type</label>
                <select id="sc-mode">
                  <option value="negotiate_phone" ${pre.mode === 'negotiate_phone' ? 'selected' : ''}>Bill Negotiation Phone Script</option>
                  <option value="cancel_email" ${pre.mode === 'cancel_email' ? 'selected' : ''}>Cancellation Email</option>
                  <option value="cancel_letter" ${pre.mode === 'cancel_letter' ? 'selected' : ''}>Formal Certified Mail Letter (Gyms / Stubborn Bills)</option>
                </select>
              </div>
            </div>
            <div class="form-grid">
              <div class="form-row">
                <label for="sc-name">Your Name</label>
                <input type="text" id="sc-name" placeholder="Alex Rivera" />
              </div>
              <div class="form-row">
                <label for="sc-email">Account Email</label>
                <input type="email" id="sc-email" placeholder="alex@example.com" />
              </div>
            </div>
            <div class="form-grid">
              <div class="form-row">
                <label for="sc-curr">Current Monthly Rate ($)</label>
                <input type="number" step="0.01" id="sc-curr" value="${pre.current_monthly_cents ? (pre.current_monthly_cents / 100).toFixed(2) : '94.99'}" />
              </div>
              <div class="form-row">
                <label for="sc-prev">Previous Rate Before Hike ($ optional)</label>
                <input type="number" step="0.01" id="sc-prev" value="${pre.previous_monthly_cents ? (pre.previous_monthly_cents / 100).toFixed(2) : '79.99'}" />
              </div>
            </div>
            <div class="form-row">
              <label for="sc-comp">Competitor Offer / Leverage (optional)</label>
              <input type="text" id="sc-comp" placeholder="e.g. T-Mobile Home Internet at $50/mo or AT&T Fiber at $55/mo" />
            </div>
            <div style="display:flex;gap:8px;flex-wrap:wrap;">
              <button type="submit" class="btn-primary">Generate Script / Letter</button>
              <button type="button" class="btn-secondary" id="btn-copy-script" hidden>Copy to Clipboard</button>
              <a class="btn-secondary" id="btn-mailto-script" hidden>Open in Email App</a>
            </div>
          </form>
        </div>

        <div class="card">
          <div class="card-head">
            <div>
              <h2 class="card-title">Generated Script &amp; Action Checklist</h2>
              <p class="card-sub" id="sc-out-subject">Click "Generate Script / Letter" to craft a tailored message</p>
            </div>
          </div>
          <div class="script-output" id="sc-out-body">Select a provider and click Generate to build your personalized cancellation email, certified letter, or step-by-step retention call script.</div>
          <ul id="sc-out-checklist" style="margin:12px 0 0;padding-left:18px;font-size:12.5px;color:var(--text-secondary);"></ul>
        </div>
      </section>

      <div class="card">
        <div class="card-head">
          <div>
            <h2 class="card-title">Direct Cancellation &amp; Negotiation Directory (${data.providers.length} Providers)</h2>
            <p class="card-sub">Verified cancellation links, difficulty ratings, and insider retention tips</p>
          </div>
          <input type="text" class="search-input" id="dir-search" placeholder="Filter providers (e.g. Comcast, Adobe, Netflix)…" />
        </div>
        <div class="provider-grid" id="provider-grid"></div>
      </div>
    `;

    const renderDirectory = (query = '') => {
      const q = query.trim().toLowerCase();
      const list = data.providers.filter(p =>
        !q || p.name.toLowerCase().includes(q) || p.category.toLowerCase().includes(q)
      );
      $('#provider-grid').innerHTML = list.map(p => {
        const diffCls = p.difficulty === 'easy' ? 'badge-green' : p.difficulty === 'medium' ? 'badge-amber' : 'badge-red';
        return `
          <div class="provider-card">
            <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:8px;">
              <div>
                <strong>${esc(p.name)}</strong>
                <div class="small muted">${esc(p.category)}</div>
              </div>
              <span class="badge ${diffCls}" style="text-transform:capitalize;">${esc(p.difficulty)}</span>
            </div>
            <div style="display:flex;gap:6px;flex-wrap:wrap;">
              ${p.negotiable ? `<span class="badge badge-blue">Negotiable · Avg ~${p.avg_savings_pct || 25}% off</span>` : ''}
              ${p.support_phone ? `<span class="badge badge-neutral mono">${esc(p.support_phone)}</span>` : ''}
            </div>
            <ol>${p.steps.map(s => `<li>${esc(s)}</li>`).join('')}</ol>
            <div style="display:flex;gap:6px;margin-top:auto;padding-top:6px;">
              <a class="btn-secondary btn-xs" href="${esc(p.cancel_url)}" target="_blank" rel="noopener noreferrer">Open Cancel Page ↗</a>
              <button class="btn-ghost btn-xs" data-use-provider="${esc(p.name)}" data-use-neg="${p.negotiable ? '1' : '0'}">Load in Generator</button>
            </div>
          </div>
        `;
      }).join('');

      $$('[data-use-provider]', root).forEach(btn => {
        btn.onclick = () => {
          $('#sc-provider').value = btn.dataset.useProvider;
          $('#sc-mode').value = btn.dataset.useNeg === '1' ? 'negotiate_phone' : 'cancel_email';
          $('#form-script-gen').requestSubmit();
          window.scrollTo({ top: 0, behavior: 'smooth' });
        };
      });
    };

    renderDirectory();
    $('#dir-search').oninput = (e) => renderDirectory(e.target.value);

    const runGen = async () => {
      const currVal = parseFloat($('#sc-curr').value);
      const prevVal = parseFloat($('#sc-prev').value);
      const res = await api('/api/cancel-hub/generate-script', {
        method: 'POST',
        body: JSON.stringify({
          provider_name: $('#sc-provider').value,
          mode: $('#sc-mode').value,
          customer_name: $('#sc-name').value || null,
          account_email: $('#sc-email').value || null,
          current_monthly_cents: isNaN(currVal) ? null : Math.round(currVal * 100),
          previous_monthly_cents: isNaN(prevVal) ? null : Math.round(prevVal * 100),
          competitor_offer: $('#sc-comp').value || null
        })
      });
      $('#sc-out-subject').textContent = res.subject;
      $('#sc-out-body').textContent = res.body;
      $('#sc-out-checklist').innerHTML = (res.checklist || []).map(c => `<li>${esc(c)}</li>`).join('');
      const copyBtn = $('#btn-copy-script');
      copyBtn.hidden = false;
      copyBtn.onclick = async () => {
        try {
          await navigator.clipboard.writeText(res.body);
          toast('Copied script to clipboard!');
        } catch (_) {
          toast('Select and copy the script text from the box.');
        }
      };
      const mailBtn = $('#btn-mailto-script');
      if (res.mailto_url) {
        mailBtn.href = res.mailto_url;
        mailBtn.hidden = false;
      } else {
        mailBtn.hidden = true;
      }
    };

    $('#form-script-gen').onsubmit = (e) => {
      e.preventDefault();
      runGen();
    };
    runGen();
  }

  // ==================== 5. TRANSACTIONS & IMPORT ====================
  async function renderTransactions(root) {
    const params = new URLSearchParams({ limit: '250' });
    if (state.txSearch) params.set('q', state.txSearch);
    if (state.txCategory && state.txCategory !== 'All') params.set('category', state.txCategory);
    if (state.txAccount && state.txAccount !== 'All') params.set('account_id', state.txAccount);

    const data = await api('/api/transactions?' + params.toString());
    const txs = data.transactions || [];

    root.innerHTML = `
      <div class="card">
        <div class="toolbar">
          <input type="text" class="search-input" id="tx-search" placeholder="Search merchant, description, category…" value="${esc(state.txSearch)}" />
          <select id="tx-filter-cat" style="max-width:190px;">
            <option value="All">All Categories</option>
            ${CATEGORIES.map(c => `<option value="${esc(c)}" ${state.txCategory === c ? 'selected' : ''}>${esc(c)}</option>`).join('')}
          </select>
          <select id="tx-filter-acc" style="max-width:210px;">
            <option value="All">All Accounts</option>
            ${state.accounts.map(a => `<option value="${esc(a.id)}" ${state.txAccount === a.id ? 'selected' : ''}>${esc(a.name)}</option>`).join('')}
          </select>
          <span class="muted small mono" style="margin-left:auto;">${txs.length} transactions shown</span>
        </div>

        <div class="table-wrap" style="max-height:620px;overflow-y:auto;">
          <table>
            <thead>
              <tr>
                <th>Date</th>
                <th>Merchant</th>
                <th>Account</th>
                <th>Category</th>
                <th class="text-right">Amount</th>
                <th class="text-right">Action</th>
              </tr>
            </thead>
            <tbody>
              ${txs.length ? txs.map(t => `
                <tr>
                  <td class="mono small muted">${esc(t.date)}</td>
                  <td>
                    <strong>${esc(t.merchant)}</strong>
                    ${t.is_recurring ? '<span class="badge badge-accent" style="margin-left:6px;">Recurring</span>' : ''}
                    <div class="small muted">${esc(t.raw_description)}</div>
                  </td>
                  <td class="small muted">${esc(t.account_name || '—')}</td>
                  <td>
                    <select class="inline-select" data-tx-cat-id="${esc(t.id)}">
                      ${CATEGORIES.map(c => `<option value="${esc(c)}" ${t.category === c ? 'selected' : ''}>${esc(c)}</option>`).join('')}
                    </select>
                  </td>
                  <td class="text-right mono ${t.amount_cents >= 0 ? 'amt-pos' : 'amt-neg'}">${fmtMoney(t.amount_cents, true)}</td>
                  <td class="text-right">
                    <button class="btn-ghost btn-xs" data-tx-del="${esc(t.id)}" title="Delete transaction">✕</button>
                  </td>
                </tr>
              `).join('') : '<tr><td colspan="6" class="empty-state">No matching transactions.</td></tr>'}
            </tbody>
          </table>
        </div>
      </div>
    `;

    let timer = null;
    $('#tx-search').oninput = (e) => {
      state.txSearch = e.target.value;
      clearTimeout(timer);
      timer = setTimeout(() => renderTransactions(root), 220);
    };
    $('#tx-filter-cat').onchange = (e) => { state.txCategory = e.target.value; renderTransactions(root); };
    $('#tx-filter-acc').onchange = (e) => { state.txAccount = e.target.value; renderTransactions(root); };

    $$('[data-tx-cat-id]', root).forEach(sel => {
      sel.onchange = async () => {
        await api(`/api/transactions/${sel.dataset.txCatId}`, {
          method: 'PATCH',
          body: JSON.stringify({ category: sel.value })
        });
        toast(`Updated category to ${sel.value}`);
      };
    });

    $$('[data-tx-del]', root).forEach(btn => {
      btn.onclick = async () => {
        await api(`/api/transactions/${btn.dataset.txDel}`, { method: 'DELETE' });
        toast('Transaction deleted.');
        renderTransactions(root);
      };
    });
  }

  // ==================== 6. BUDGETS & RULES ====================
  async function renderBudgets(root) {
    const [bData, rData] = await Promise.all([api('/api/budgets'), api('/api/rules')]);
    const pacePct = Math.min(100, Math.max(0, bData.month_pace_pct || 50));

    root.innerHTML = `
      <section class="grid-asymmetric">
        <div class="card">
          <div class="card-head">
            <div>
              <h2 class="card-title">Monthly Category Budgets (${esc(bData.month)})</h2>
              <p class="card-sub">Vertical black line marks today's month pace (${pacePct}% through the month)</p>
            </div>
          </div>

          <div class="budget-list">
            ${(bData.budgets || []).map(b => {
              const barColor = b.pace_status === 'over' ? 'var(--red)' : b.pace_status === 'caution' ? 'var(--amber)' : 'var(--accent)';
              const pill = b.pace_status === 'over'
                ? '<span class="badge badge-red">Over Budget</span>'
                : b.pace_status === 'caution'
                ? '<span class="badge badge-amber">Ahead of Pace</span>'
                : '<span class="badge badge-green">On Track</span>';
              return `
                <div class="budget-item">
                  <div class="budget-top">
                    <div style="display:flex;align-items:center;gap:8px;">
                      <strong>${esc(b.category)}</strong>
                      ${pill}
                    </div>
                    <div class="mono small">
                      <strong>${fmtMoney(b.spent_cents)}</strong> / ${fmtMoney(b.monthly_limit_cents)}
                      <button class="btn-ghost btn-xs" data-del-budget="${esc(b.id)}" style="margin-left:6px;">✕</button>
                    </div>
                  </div>
                  <div class="progress-track">
                    <div class="progress-fill" style="width:${Math.min(100, b.pct_used)}%;background:${barColor};"></div>
                    <div class="pace-marker" style="left:${pacePct}%;" title="Day-of-month pace (${pacePct}%)"></div>
                  </div>
                  <div class="small muted mono">
                    ${b.remaining_cents >= 0 ? `${fmtMoney(b.remaining_cents)} remaining` : `${fmtMoney(Math.abs(b.remaining_cents))} over limit`} · ${b.pct_used}% used
                  </div>
                </div>
              `;
            }).join('') || '<div class="empty-state">No budgets set yet.</div>'}
          </div>

          <form id="form-add-budget" style="display:flex;gap:8px;margin-top:16px;flex-wrap:wrap;">
            <select id="bud-cat" style="flex:1;min-width:160px;">
              ${CATEGORIES.filter(c => c !== 'Income').map(c => `<option>${esc(c)}</option>`).join('')}
            </select>
            <input type="number" id="bud-limit" placeholder="Monthly limit ($)" min="10" step="10" style="max-width:160px;" required />
            <button type="submit" class="btn-primary btn-sm">Set Budget</button>
          </form>
        </div>

        <div class="card">
          <div class="card-head">
            <div>
              <h2 class="card-title">Auto-Categorization Rules</h2>
              <p class="card-sub">Pipe-separated keywords matched on import</p>
            </div>
            <button class="btn-secondary btn-sm" id="btn-apply-rules">Re-Apply All Rules</button>
          </div>

          <form id="form-add-rule" style="display:flex;flex-direction:column;gap:8px;margin-bottom:14px;">
            <input type="text" id="rule-pat" placeholder="Keywords (e.g. costco|trader joe|wegmans)" required />
            <div style="display:flex;gap:8px;">
              <select id="rule-cat">
                ${CATEGORIES.map(c => `<option>${esc(c)}</option>`).join('')}
              </select>
              <button type="submit" class="btn-primary btn-sm">Add Rule</button>
            </div>
          </form>

          <div class="table-wrap" style="max-height:420px;overflow-y:auto;">
            <table>
              <thead><tr><th>Match Keywords</th><th>Category</th><th></th></tr></thead>
              <tbody>
                ${(rData.rules || []).map(r => `
                  <tr>
                    <td class="mono small rule-pattern">${esc(r.pattern)}</td>
                    <td><span class="badge badge-neutral">${esc(r.category)}</span></td>
                    <td class="text-right"><button class="btn-ghost btn-xs" data-del-rule="${esc(r.id)}">✕</button></td>
                  </tr>
                `).join('')}
              </tbody>
            </table>
          </div>
        </div>
      </section>
    `;

    $('#form-add-budget').onsubmit = async (e) => {
      e.preventDefault();
      await api('/api/budgets', {
        method: 'POST',
        body: JSON.stringify({
          category: $('#bud-cat').value,
          monthly_limit_cents: Math.round(Number($('#bud-limit').value) * 100)
        })
      });
      toast('Monthly budget saved!');
      renderBudgets(root);
    };

    $$('[data-del-budget]', root).forEach(btn => {
      btn.onclick = async () => {
        await api(`/api/budgets/${btn.dataset.delBudget}`, { method: 'DELETE' });
        renderBudgets(root);
      };
    });

    $('#form-add-rule').onsubmit = async (e) => {
      e.preventDefault();
      await api('/api/rules', {
        method: 'POST',
        body: JSON.stringify({ pattern: $('#rule-pat').value, category: $('#rule-cat').value, priority: 5 })
      });
      toast('Auto-categorization rule added!');
      renderBudgets(root);
    };

    $('#btn-apply-rules').onclick = async () => {
      const r = await api('/api/rules/apply', { method: 'POST' });
      toast(`Updated ${r.updated_transactions} transactions using current rules.`);
    };

    $$('[data-del-rule]', root).forEach(btn => {
      btn.onclick = async () => {
        await api(`/api/rules/${btn.dataset.delRule}`, { method: 'DELETE' });
        renderBudgets(root);
      };
    });
  }

  // ==================== 7. NET WORTH & GOALS ====================
  async function renderNetWorth(root) {
    const [nwData, gData] = await Promise.all([api('/api/networth/history'), api('/api/goals')]);
    const assets = state.accounts.filter(a => a.balance_cents >= 0);
    const liabs = state.accounts.filter(a => a.balance_cents < 0);
    const totalAssets = assets.reduce((s, a) => s + a.balance_cents, 0);
    const totalLiab = liabs.reduce((s, a) => s + Math.abs(a.balance_cents), 0);
    const netWorth = totalAssets - totalLiab;

    root.innerHTML = `
      <section class="kpi-grid">
        <div class="kpi-card">
          <div class="kpi-label">Total Net Worth</div>
          <div class="kpi-value mono">${fmtWhole(netWorth)}</div>
          <div class="kpi-meta">Assets minus liabilities</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Total Assets</div>
          <div class="kpi-value mono amt-pos">${fmtWhole(totalAssets)}</div>
          <div class="kpi-meta">${assets.length} asset accounts</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Total Liabilities</div>
          <div class="kpi-value mono" style="color:var(--red);">${fmtWhole(totalLiab)}</div>
          <div class="kpi-meta">${liabs.length} credit / loan accounts</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Active Savings Goals</div>
          <div class="kpi-value mono">${(gData.goals || []).length}</div>
          <div class="kpi-meta">Track milestones &amp; contributions</div>
        </div>
      </section>

      <div class="card">
        <div class="card-head">
          <div>
            <h2 class="card-title">Net Worth Trajectory</h2>
            <p class="card-sub">6-month progression of total net worth</p>
          </div>
        </div>
        ${OrbitCharts.renderLineChart(nwData.history || [], 'net_worth_cents', 'label', '#0f766e')}
      </div>

      <section class="grid-2">
        <div class="card">
          <div class="card-head">
            <h2 class="card-title">Accounts</h2>
            <button class="btn-primary btn-sm" id="btn-nw-add-acc">+ Add Account</button>
          </div>
          <div class="table-wrap">
            <table>
              <thead><tr><th>Account</th><th>Type</th><th class="text-right">Balance</th><th></th></tr></thead>
              <tbody>
                ${state.accounts.map(a => `
                  <tr>
                    <td>
                      <strong>${esc(a.name)}</strong>
                      <div class="small muted">${esc(a.institution)}${a.mask ? ` · ••${esc(a.mask)}` : ''}</div>
                    </td>
                    <td><span class="badge badge-neutral" style="text-transform:capitalize;">${esc(a.account_type)}</span></td>
                    <td class="text-right mono ${a.balance_cents >= 0 ? 'amt-pos' : 'amt-neg'}">${fmtMoney(a.balance_cents)}</td>
                    <td class="text-right">
                      <button class="btn-ghost btn-xs" data-del-acc="${esc(a.id)}">✕</button>
                    </td>
                  </tr>
                `).join('') || '<tr><td colspan="4" class="empty-state">No accounts yet.</td></tr>'}
              </tbody>
            </table>
          </div>
        </div>

        <div class="card">
          <div class="card-head">
            <h2 class="card-title">Savings Goals</h2>
            <button class="btn-primary btn-sm" id="btn-nw-add-goal">+ New Goal</button>
          </div>
          <div class="budget-list">
            ${(gData.goals || []).map(g => {
              const pct = g.target_cents > 0 ? Math.min(100, Math.round((g.current_cents / g.target_cents) * 100)) : 0;
              return `
                <div class="budget-item">
                  <div class="budget-top">
                    <div>
                      <strong>${esc(g.name)}</strong>
                      ${g.target_date ? `<span class="small muted" style="margin-left:6px;">Target ${esc(g.target_date)}</span>` : ''}
                    </div>
                    <div style="display:flex;gap:4px;">
                      <button class="btn-secondary btn-xs" data-goal-add="${esc(g.id)}" data-cents="10000">+$100</button>
                      <button class="btn-secondary btn-xs" data-goal-add="${esc(g.id)}" data-cents="50000">+$500</button>
                      <button class="btn-ghost btn-xs" data-goal-del="${esc(g.id)}">✕</button>
                    </div>
                  </div>
                  <div class="progress-track">
                    <div class="progress-fill" style="width:${pct}%;background:${esc(g.color || '#0f766e')};"></div>
                  </div>
                  <div class="small mono muted">${fmtWhole(g.current_cents)} of ${fmtWhole(g.target_cents)} (${pct}%) · +${fmtWhole(g.monthly_contribution_cents)}/mo planned</div>
                </div>
              `;
            }).join('') || '<div class="empty-state">Create a savings goal to track progress.</div>'}
          </div>
        </div>
      </section>
    `;

    $('#btn-nw-add-acc').onclick = () => openModal('modal-add-account');
    $('#btn-nw-add-goal').onclick = () => openModal('modal-add-goal');

    $$('[data-del-acc]', root).forEach(btn => {
      btn.onclick = async () => {
        await api(`/api/accounts/${btn.dataset.delAcc}`, { method: 'DELETE' });
        toast('Account removed.');
        await refreshAccountsCache();
        renderNetWorth(root);
      };
    });

    $$('[data-goal-add]', root).forEach(btn => {
      btn.onclick = async () => {
        await api(`/api/goals/${btn.dataset.goalAdd}`, {
          method: 'PATCH',
          body: JSON.stringify({ add_cents: Number(btn.dataset.cents) })
        });
        toast('Contribution logged!');
        renderNetWorth(root);
      };
    });

    $$('[data-goal-del]', root).forEach(btn => {
      btn.onclick = async () => {
        await api(`/api/goals/${btn.dataset.goalDel}`, { method: 'DELETE' });
        renderNetWorth(root);
      };
    });
  }

  // ==================== 8. BANK SYNC & SETTINGS ====================
  async function renderSyncSettings(root) {
    const cfg = await api('/api/sync/config');
    root.innerHTML = `
      <section class="grid-2">
        <div class="card">
          <div class="card-head">
            <div>
              <h2 class="card-title">SimpleFIN Bridge (US / Canada Bank Sync)</h2>
              <p class="card-sub">Community-favorite privacy-first bank bridge (~$1.50/mo directly to SimpleFIN)</p>
            </div>
            <span class="badge ${cfg.simplefin_configured ? 'badge-green' : 'badge-neutral'}">
              ${cfg.simplefin_configured ? 'Connected' : 'Not Connected'}
            </span>
          </div>
          <p class="small muted">
            Get a single-use Base64 Setup Token at <strong>beta-bridge.simplefin.org</strong> and paste it below. OrbitMoney exchanges it locally and stores the Access URL only in your local SQLite database.
          </p>
          <form id="form-sf-claim" style="display:flex;flex-direction:column;gap:10px;">
            <input type="text" id="sf-token" placeholder="Paste Base64 SimpleFIN Setup Token…" required />
            <div style="display:flex;gap:8px;flex-wrap:wrap;">
              <button type="submit" class="btn-primary btn-sm">Claim Setup Token</button>
              <button type="button" class="btn-secondary btn-sm" id="btn-sf-run" ${cfg.simplefin_configured ? '' : 'disabled'}>Run Bank Sync Now</button>
            </div>
          </form>
          ${cfg.simplefin_last_sync ? `<p class="small muted mono" style="margin-top:10px;">Last synced: ${esc(cfg.simplefin_last_sync)}</p>` : ''}
        </div>

        <div class="card">
          <div class="card-head">
            <div>
              <h2 class="card-title">Plaid API Adapter (Optional BYO Keys)</h2>
              <p class="card-sub">Use your own Plaid Sandbox / Development / Production API credentials</p>
            </div>
            <span class="badge ${cfg.plaid_configured ? 'badge-green' : 'badge-neutral'}">
              ${cfg.plaid_configured ? `Configured (${esc(cfg.plaid_env)})` : 'Not Configured'}
            </span>
          </div>
          <form id="form-plaid" style="display:flex;flex-direction:column;gap:10px;">
            <div class="form-row">
              <label for="plaid-env">Environment</label>
              <select id="plaid-env">
                <option value="sandbox" ${cfg.plaid_env === 'sandbox' ? 'selected' : ''}>Sandbox</option>
                <option value="development" ${cfg.plaid_env === 'development' ? 'selected' : ''}>Development</option>
                <option value="production" ${cfg.plaid_env === 'production' ? 'selected' : ''}>Production</option>
              </select>
            </div>
            <div class="form-grid">
              <input type="text" id="plaid-cid" placeholder="PLAID_CLIENT_ID" />
              <input type="password" id="plaid-sec" placeholder="PLAID_SECRET" />
            </div>
            <div style="display:flex;gap:8px;flex-wrap:wrap;">
              <button type="submit" class="btn-primary btn-sm">Save Credentials</button>
              <button type="button" class="btn-secondary btn-sm" id="btn-plaid-test">Test Plaid Connection</button>
            </div>
          </form>
        </div>
      </section>

      <section class="grid-2">
        <div class="card">
          <div class="card-head">
            <h2 class="card-title">Alert Thresholds</h2>
          </div>
          <form id="form-alerts-cfg" style="display:flex;gap:10px;align-items:flex-end;flex-wrap:wrap;">
            <div class="form-row" style="flex:1;min-width:200px;">
              <label for="low-bal-thresh">Low Checking Balance Alert ($)</label>
              <input type="number" id="low-bal-thresh" min="0" step="50" value="${Math.round((cfg.low_balance_threshold_cents || 100000) / 100)}" required />
            </div>
            <button type="submit" class="btn-primary btn-sm">Save Threshold</button>
          </form>
        </div>

        <div class="card">
          <div class="card-head">
            <h2 class="card-title">Local Data &amp; Demo Controls</h2>
          </div>
          <p class="small muted">All data stays in your local SQLite file. Reset to the 6-month sample dataset anytime, or clear everything to start clean with your own CSV/OFX statements.</p>
          <div style="display:flex;gap:8px;flex-wrap:wrap;">
            <button class="btn-secondary btn-sm" id="btn-demo-reload">Reset / Load 6-Month Demo Data</button>
            <button class="btn-danger btn-sm" id="btn-demo-clear">Clear All Data (Start Fresh)</button>
            <a class="btn-ghost btn-sm" href="/api/export/transactions.csv" download>Download Full CSV Backup</a>
          </div>
        </div>
      </section>
    `;

    $('#form-sf-claim').onsubmit = async (e) => {
      e.preventDefault();
      try {
        const res = await api('/api/sync/simplefin/claim', {
          method: 'POST',
          body: JSON.stringify({ setup_token: $('#sf-token').value })
        });
        toast(res.message || 'SimpleFIN connected!');
        renderSyncSettings(root);
      } catch (err) { toast(err.message, true); }
    };

    $('#btn-sf-run').onclick = async () => {
      try {
        const res = await api('/api/sync/simplefin/run', { method: 'POST' });
        toast(`Synced ${res.accounts_synced} accounts and ${res.transactions_imported} new transactions.`);
        renderSyncSettings(root);
      } catch (err) { toast(err.message, true); }
    };

    $('#form-plaid').onsubmit = async (e) => {
      e.preventDefault();
      await api('/api/sync/settings', {
        method: 'POST',
        body: JSON.stringify({
          plaid_env: $('#plaid-env').value,
          plaid_client_id: $('#plaid-cid').value,
          plaid_secret: $('#plaid-sec').value
        })
      });
      toast('Plaid settings saved locally.');
      renderSyncSettings(root);
    };

    $('#btn-plaid-test').onclick = async () => {
      try {
        const res = await api('/api/sync/plaid/test', { method: 'POST' });
        toast(`Plaid ${res.env} connected! Link token: ${res.link_token_preview}`);
      } catch (err) { toast(err.message, true); }
    };

    $('#form-alerts-cfg').onsubmit = async (e) => {
      e.preventDefault();
      await api('/api/sync/settings', {
        method: 'POST',
        body: JSON.stringify({ low_balance_threshold_cents: Math.round(Number($('#low-bal-thresh').value) * 100) })
      });
      toast('Low balance alert threshold updated.');
    };

    $('#btn-demo-reload').onclick = async () => {
      await api('/api/demo/load', { method: 'POST' });
      toast('Loaded fresh 6-month demo dataset!');
      navigate('overview');
    };

    $('#btn-demo-clear').onclick = async () => {
      await api('/api/demo/clear', { method: 'POST' });
      toast('All local data cleared — ready for your own statements.');
      navigate('overview');
    };
  }

  // ==================== GLOBAL EVENTS & MODALS ====================
  function wireGlobalEvents() {
    $$('.nav-item').forEach(btn => {
      btn.addEventListener('click', () => navigate(btn.dataset.view));
    });

    $('#btn-menu-toggle').onclick = () => $('#sidebar').classList.toggle('open');
    $('#btn-theme-toggle').onclick = () => {
      const isDark = document.documentElement.getAttribute('data-theme') === 'dark';
      applyTheme(!isDark);
    };

    // Light dismiss for all native <dialog> modals
    $$('dialog.modal').forEach(dlg => {
      dlg.addEventListener('click', (e) => {
        if (e.target === dlg) dlg.close();
      });
    });
    $$('[data-close-modal]').forEach(btn => {
      btn.addEventListener('click', () => closeModal(btn.dataset.closeModal));
    });

    $('#btn-open-import').onclick = () => openModal('modal-import');
    $('#btn-open-add-tx').onclick = () => {
      $('#tx-date').value = new Date().toISOString().slice(0, 10);
      openModal('modal-add-tx');
    };

    $('#import-file').onchange = async (e) => {
      const file = e.target.files?.[0];
      if (!file) return;
      const text = await file.text();
      $('#import-text').value = text;
      const lower = file.name.toLowerCase();
      if (lower.endsWith('.ofx') || lower.endsWith('.qfx')) {
        $('#import-format').value = 'ofx';
      } else {
        $('#import-format').value = 'csv';
      }
      toast(`Loaded ${file.name} (${text.length.toLocaleString()} bytes)`);
    };

    $('#btn-fill-sample-csv').onclick = () => {
      const today = new Date();
      const fmt = (mAgo, day) => {
        const d = new Date(today.getFullYear(), today.getMonth() - mAgo, day);
        return d.toISOString().slice(0, 10);
      };
      $('#import-format').value = 'csv';
      $('#import-text').value = [
        'Date,Description,Amount',
        `${fmt(3, 5)},SIRIUSXM RADIO SUBSCRIPTION,-18.99`,
        `${fmt(2, 5)},SIRIUSXM RADIO SUBSCRIPTION,-18.99`,
        `${fmt(1, 5)},SIRIUSXM RADIO SUBSCRIPTION,-23.99`,
        `${fmt(0, 5)},SIRIUSXM RADIO SUBSCRIPTION,-23.99`,
        `${fmt(0, 11)},BLUE BOTTLE COFFEE OAKLAND,-8.75`,
      ].join('\n');
    };

    $('#form-import').onsubmit = async (e) => {
      e.preventDefault();
      const format = $('#import-format').value;
      const endpoint = format === 'ofx' ? '/api/import/ofx' : '/api/import/csv';
      try {
        const res = await api(endpoint, {
          method: 'POST',
          body: JSON.stringify({
            account_id: $('#import-account').value || null,
            content: $('#import-text').value
          })
        });
        closeModal('modal-import');
        $('#import-text').value = '';
        toast(`Imported ${res.imported_count} new (${res.duplicate_count} duplicates skipped). ${res.detected_recurring_count} recurring bills tracked!`);
        navigate(state.view);
      } catch (err) {
        toast(err.message, true);
      }
    };

    $('#form-add-tx').onsubmit = async (e) => {
      e.preventDefault();
      const amt = Math.round(Number($('#tx-amount').value) * 100);
      const signed = $('#tx-type').value === 'income' ? Math.abs(amt) : -Math.abs(amt);
      try {
        await api('/api/transactions', {
          method: 'POST',
          body: JSON.stringify({
            account_id: $('#tx-account').value,
            date: $('#tx-date').value,
            merchant: $('#tx-merchant').value,
            amount_cents: signed,
            category: $('#tx-category').value || null
          })
        });
        closeModal('modal-add-tx');
        $('#form-add-tx').reset();
        toast('Transaction saved!');
        navigate(state.view);
      } catch (err) {
        toast(err.message, true);
      }
    };

    $('#neg-new-monthly').oninput = updateNegPreview;
    $('#form-negotiate').onsubmit = async (e) => {
      e.preventDefault();
      const id = $('#neg-rec-id').value;
      const oldCents = Number($('#neg-new-monthly').dataset.oldCents || 0);
      const newCents = Math.round(Number($('#neg-new-monthly').value || 0) * 100);
      const annualSaved = Math.max(0, (oldCents - newCents) * 12);
      await api(`/api/recurring/${id}`, {
        method: 'PATCH',
        body: JSON.stringify({ status: 'negotiated', saved_annual_cents: annualSaved })
      });
      closeModal('modal-negotiate');
      toast(`Logged ${fmtWhole(annualSaved)}/yr in bill negotiation savings!`);
      navigate(state.view);
    };

    $('#form-add-account').onsubmit = async (e) => {
      e.preventDefault();
      const type = $('#acc-type').value;
      const rawAmt = Math.round(Number($('#acc-balance').value) * 100);
      const signed = (type === 'credit' || type === 'loan') ? -Math.abs(rawAmt) : Math.abs(rawAmt);
      await api('/api/accounts', {
        method: 'POST',
        body: JSON.stringify({
          name: $('#acc-name').value,
          institution: $('#acc-inst').value,
          account_type: type,
          balance_cents: signed,
          mask: $('#acc-mask').value || null
        })
      });
      closeModal('modal-add-account');
      $('#form-add-account').reset();
      toast('Account added!');
      navigate('networth');
    };

    $('#form-add-goal').onsubmit = async (e) => {
      e.preventDefault();
      await api('/api/goals', {
        method: 'POST',
        body: JSON.stringify({
          name: $('#goal-name').value,
          target_cents: Math.round(Number($('#goal-target').value) * 100),
          current_cents: Math.round(Number($('#goal-current').value || 0) * 100),
          monthly_contribution_cents: Math.round(Number($('#goal-monthly').value || 0) * 100),
          target_date: $('#goal-date').value || null
        })
      });
      closeModal('modal-add-goal');
      $('#form-add-goal').reset();
      toast('Savings goal created!');
      navigate('networth');
    };
  }

  initTheme();
  wireGlobalEvents();
  navigate('overview');
})();
