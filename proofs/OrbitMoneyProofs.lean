import OrbitMoneyProofs.FinancialKernel
import OrbitMoneyProofs.DateMath

-- Axiom audit: only standard Lean axioms (or none) may appear in CI output.
#print axioms OrbitMoney.FinancialKernel.assets_nonneg
#print axioms OrbitMoney.FinancialKernel.liabilities_nonneg
#print axioms OrbitMoney.FinancialKernel.netWorth_eq_sumBalances
#print axioms OrbitMoney.FinancialKernel.annualMultiplier_pos
#print axioms OrbitMoney.FinancialKernel.annualCost_ge_charge
#print axioms OrbitMoney.FinancialKernel.annualCost_mono
#print axioms OrbitMoney.FinancialKernel.clamp_bounds
#print axioms OrbitMoney.FinancialKernel.computeSavedAnnual_bounds
#print axioms OrbitMoney.FinancialKernel.active_and_ignored_zero_savings
#print axioms OrbitMoney.FinancialKernel.effectiveAnnualCost_bounds
#print axioms OrbitMoney.FinancialKernel.negotiated_conservation
#print axioms OrbitMoney.FinancialKernel.income_never_hikes
#print axioms OrbitMoney.FinancialKernel.detectPriceHike_nonneg
#print axioms OrbitMoney.FinancialKernel.detectPriceHike_implies_increase
#print axioms OrbitMoney.FinancialKernel.no_increase_no_hike
#print axioms OrbitMoney.FinancialKernel.budget_conservation
#print axioms OrbitMoney.DateMath.daysInMonth_bounds
#print axioms OrbitMoney.DateMath.addMonths_preserves_valid
#print axioms OrbitMoney.DateMath.unix_epoch_is_zero
#print axioms OrbitMoney.DateMath.hinnant_boundary_roundtrips
