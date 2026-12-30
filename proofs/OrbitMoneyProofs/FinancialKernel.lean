/-!
  Formal proofs for OrbitMoney's pure financial kernel (src/detector.rs & src/api.rs).
  Zero external dependencies, zero sorry/admit, zero custom axioms.
-/

namespace OrbitMoney.FinancialKernel

/-! ## Net Worth Accounting Identity -/

def assets : List Int → Int
  | [] => 0
  | b :: bs => (if b ≥ 0 then b else 0) + assets bs

def liabilities : List Int → Int
  | [] => 0
  | b :: bs => (if b ≥ 0 then 0 else -b) + liabilities bs

def sumBalances : List Int → Int
  | [] => 0
  | b :: bs => b + sumBalances bs

def netWorth (bs : List Int) : Int :=
  assets bs - liabilities bs

theorem assets_nonneg (bs : List Int) : assets bs ≥ 0 := by
  induction bs with
  | nil => simp [assets]
  | cons b bs ih =>
    simp [assets]
    split <;> omega

theorem liabilities_nonneg (bs : List Int) : liabilities bs ≥ 0 := by
  induction bs with
  | nil => simp [liabilities]
  | cons b bs ih =>
    simp [liabilities]
    split <;> omega

theorem netWorth_eq_sumBalances (bs : List Int) : netWorth bs = sumBalances bs := by
  induction bs with
  | nil => simp [netWorth, assets, liabilities, sumBalances]
  | cons b bs ih =>
    simp only [netWorth, assets, liabilities, sumBalances] at ih ⊢
    split <;> omega

/-! ## Recurring Cadence & Cost Kernel -/

inductive RecurringStatus where
  | active
  | canceled
  | negotiated
  | ignored
  deriving DecidableEq, Repr

inductive Cadence where
  | weekly
  | biweekly
  | monthly
  | quarterly
  | annual
  deriving DecidableEq, Repr

def annualMultiplier : Cadence → Int
  | .weekly => 52
  | .biweekly => 26
  | .monthly => 12
  | .quarterly => 4
  | .annual => 1

theorem annualMultiplier_pos (c : Cadence) : annualMultiplier c ≥ 1 := by
  cases c <;> decide

def annualCost (c : Cadence) (chargeCents : Int) : Int :=
  chargeCents * annualMultiplier c

theorem annualCost_ge_charge (c : Cadence) (chargeCents : Int) (h : chargeCents ≥ 0) :
    annualCost c chargeCents ≥ chargeCents := by
  cases c <;> simp [annualCost, annualMultiplier] <;> omega

theorem annualCost_mono (c : Cadence) (a b : Int) (h : a ≤ b) :
    annualCost c a ≤ annualCost c b := by
  cases c <;> simp [annualCost, annualMultiplier] <;> omega

/-! ## Savings Clamping & Effective Annual Cost Conservation -/

def nonneg (x : Int) : Int :=
  if x ≥ 0 then x else 0

theorem nonneg_ge_zero (x : Int) : 0 ≤ nonneg x := by
  unfold nonneg
  split <;> omega

def clamp (lo hi x : Int) : Int :=
  if x < lo then lo
  else if x > hi then hi
  else x

theorem clamp_bounds (lo hi x : Int) (h : lo ≤ hi) :
    lo ≤ clamp lo hi x ∧ clamp lo hi x ≤ hi := by
  unfold clamp
  split
  · omega
  · split <;> omega

def computeSavedAnnual (cost : Int) (st : RecurringStatus) (req : Option Int) : Int :=
  match st with
  | .active => 0
  | .ignored => 0
  | .canceled =>
    match req with
    | some s => clamp 0 (nonneg cost) s
    | none => nonneg cost
  | .negotiated =>
    match req with
    | some s => clamp 0 (nonneg cost) s
    | none => 0

theorem computeSavedAnnual_bounds (cost : Int) (st : RecurringStatus) (req : Option Int) :
    0 ≤ computeSavedAnnual cost st req ∧ computeSavedAnnual cost st req ≤ nonneg cost := by
  have hcap : 0 ≤ nonneg cost := nonneg_ge_zero cost
  cases st <;> cases req <;> dsimp [computeSavedAnnual]
  · exact ⟨Int.le_refl 0, hcap⟩
  · exact ⟨Int.le_refl 0, hcap⟩
  · exact ⟨hcap, Int.le_refl _⟩
  · exact clamp_bounds 0 (nonneg cost) _ hcap
  · exact ⟨Int.le_refl 0, hcap⟩
  · exact clamp_bounds 0 (nonneg cost) _ hcap
  · exact ⟨Int.le_refl 0, hcap⟩
  · exact ⟨Int.le_refl 0, hcap⟩

theorem active_and_ignored_zero_savings (cost : Int) (req : Option Int) :
    computeSavedAnnual cost .active req = 0 ∧ computeSavedAnnual cost .ignored req = 0 := by
  exact ⟨rfl, rfl⟩

def effectiveAnnualCost (cost : Int) (st : RecurringStatus) (saved : Int) : Int :=
  match st with
  | .active => nonneg cost
  | .negotiated => nonneg (cost - saved)
  | .canceled => 0
  | .ignored => 0

theorem effectiveAnnualCost_bounds
    (cost : Int) (st : RecurringStatus) (saved : Int)
    (hC : 0 ≤ cost) (hS : 0 ≤ saved) (hSC : saved ≤ cost) :
    0 ≤ effectiveAnnualCost cost st saved ∧ effectiveAnnualCost cost st saved ≤ cost := by
  cases st <;> dsimp [effectiveAnnualCost, nonneg] <;> (try split) <;> omega

theorem negotiated_conservation
    (cost saved : Int) (hS : 0 ≤ saved) (hSC : saved ≤ cost) :
    effectiveAnnualCost cost .negotiated saved + saved = cost := by
  dsimp [effectiveAnnualCost, nonneg]
  split <;> omega

/-! ## Price-Hike Detector Safety (matches `detect_price_hike_cents` in src/detector.rs) -/

def detectPriceHike (isIncome : Bool) (lastAmt prevAmt : Int) : Int :=
  if isIncome = true then 0
  else if prevAmt ≤ 0 then 0
  else if lastAmt - prevAmt < 50 then 0
  else if (lastAmt - prevAmt) * 100 ≥ prevAmt * 3 then lastAmt - prevAmt
  else 0

theorem income_never_hikes (lastAmt prevAmt : Int) :
    detectPriceHike true lastAmt prevAmt = 0 := by
  simp [detectPriceHike]

theorem detectPriceHike_nonneg (isIncome : Bool) (lastAmt prevAmt : Int) :
    0 ≤ detectPriceHike isIncome lastAmt prevAmt := by
  unfold detectPriceHike
  split
  · omega
  · split
    · omega
    · split
      · omega
      · split <;> omega

theorem detectPriceHike_implies_increase (isIncome : Bool) (lastAmt prevAmt : Int)
    (h : detectPriceHike isIncome lastAmt prevAmt > 0) :
    isIncome = false ∧ prevAmt > 0 ∧ lastAmt - prevAmt ≥ 50 ∧
    (lastAmt - prevAmt) * 100 ≥ prevAmt * 3 := by
  unfold detectPriceHike at h
  split at h
  · omega
  · split at h
    · omega
    · split at h
      · omega
      · split at h
        · refine ⟨?_, ?_, ?_, ?_⟩
          · cases isIncome <;> simp_all
          · omega
          · omega
          · omega
        · omega

theorem no_increase_no_hike (isIncome : Bool) (lastAmt prevAmt : Int) (h : lastAmt ≤ prevAmt) :
    detectPriceHike isIncome lastAmt prevAmt = 0 := by
  unfold detectPriceHike
  split
  · rfl
  · split
    · rfl
    · split
      · rfl
      · omega

/-! ## Budget Conservation -/

def budgetRemaining (limitCents spentCents : Int) : Int :=
  limitCents - spentCents

theorem budget_conservation (limitCents spentCents : Int) :
    budgetRemaining limitCents spentCents + spentCents = limitCents := by
  unfold budgetRemaining
  omega

end OrbitMoney.FinancialKernel
