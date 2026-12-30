use crate::date::Date;
use crate::models::{GenerateScriptRequest, GeneratedScriptResponse, ProviderGuide};

pub fn provider_directory() -> Vec<ProviderGuide> {
    vec![
        ProviderGuide {
            slug: "netflix".into(),
            name: "Netflix".into(),
            category: "Streaming".into(),
            cancel_url: "https://www.netflix.com/cancelplan".into(),
            support_phone: Some("1-844-505-2993".into()),
            support_email: None,
            difficulty: "easy".into(),
            negotiable: false,
            avg_savings_pct: None,
            steps: vec![
                "Sign in at netflix.com/account.".into(),
                "Click 'Cancel Membership' under Membership & Billing.".into(),
                "Click 'Finish Cancellation' — access continues through the end of your billing cycle.".into(),
            ],
            negotiation_tips: vec![
                "Consider rotating streaming services monthly or downgrading to the Standard with Ads plan.".into(),
            ],
        },
        ProviderGuide {
            slug: "spotify".into(),
            name: "Spotify".into(),
            category: "Streaming".into(),
            cancel_url: "https://www.spotify.com/account/subscription/".into(),
            support_phone: None,
            support_email: Some("support@spotify.com".into()),
            difficulty: "easy".into(),
            negotiable: false,
            avg_savings_pct: None,
            steps: vec![
                "Open spotify.com/account in a web browser (not the iOS app).".into(),
                "Under 'Your Plan', select 'Change Plan'.".into(),
                "Scroll to 'Spotify Free' and click 'Cancel Premium'.".into(),
            ],
            negotiation_tips: vec![
                "Switching to a Duo or Family split can cut per-person cost by 35–50%.".into(),
            ],
        },
        ProviderGuide {
            slug: "hulu".into(),
            name: "Hulu".into(),
            category: "Streaming".into(),
            cancel_url: "https://secure.hulu.com/account".into(),
            support_phone: Some("1-888-265-6650".into()),
            support_email: None,
            difficulty: "easy".into(),
            negotiable: true,
            avg_savings_pct: Some(50),
            steps: vec![
                "Go to secure.hulu.com/account and open 'Your Subscription'.".into(),
                "Select 'Cancel' — Hulu often displays a 1–6 month retention discount on this screen.".into(),
                "Click 'Continue to Cancel' if you don't want the retention offer.".into(),
            ],
            negotiation_tips: vec![
                "Hulu's cancel flow regularly offers 50% off for 3–6 months or a pause option.".into(),
            ],
        },
        ProviderGuide {
            slug: "max".into(),
            name: "Max".into(),
            category: "Streaming".into(),
            cancel_url: "https://auth.max.com/subscription".into(),
            support_phone: Some("1-855-442-6629".into()),
            support_email: None,
            difficulty: "easy".into(),
            negotiable: true,
            avg_savings_pct: Some(30),
            steps: vec![
                "Visit auth.max.com/subscription and verify who bills you (direct vs. Apple/Amazon).".into(),
                "Select 'Cancel Your Subscription' and confirm.".into(),
            ],
            negotiation_tips: vec![
                "Max frequently presents a 3-month discounted save offer right before final confirmation.".into(),
            ],
        },
        ProviderGuide {
            slug: "disney-plus".into(),
            name: "Disney+".into(),
            category: "Streaming".into(),
            cancel_url: "https://www.disneyplus.com/account".into(),
            support_phone: Some("1-888-905-7888".into()),
            support_email: None,
            difficulty: "easy".into(),
            negotiable: false,
            avg_savings_pct: None,
            steps: vec![
                "Log in at disneyplus.com/account.".into(),
                "Click your current subscription under 'Subscription'.".into(),
                "Select 'Cancel Subscription' and confirm.".into(),
            ],
            negotiation_tips: vec![
                "If you also pay for Hulu, the Duo bundle saves compared to paying separately.".into(),
            ],
        },
        ProviderGuide {
            slug: "comcast-xfinity".into(),
            name: "Comcast Xfinity".into(),
            category: "Internet & Cable".into(),
            cancel_url: "https://www.xfinity.com/cancel".into(),
            support_phone: Some("1-800-934-6489".into()),
            support_email: None,
            difficulty: "hard".into(),
            negotiable: true,
            avg_savings_pct: Some(28),
            steps: vec![
                "Call 1-800-934-6489 and say 'Cancel Service' to route directly to the Retention Department.".into(),
                "Have a local competitor rate (AT&T Fiber, T-Mobile Home Internet $50/mo) ready.".into(),
                "Ask for the current new-customer promotional rate or Loyalty 12-month credit.".into(),
                "If canceling, return rented gateway equipment at an Xfinity Store and keep the receipt.".into(),
            ],
            negotiation_tips: vec![
                "Never accept the first offer from Tier 1 support — politely ask for Customer Retention.".into(),
                "Mentioning T-Mobile 5G Home Internet ($50/mo) or fiber availability unlocks $15–$35/mo discounts.".into(),
                "Buying your own DOCSIS 3.1 modem eliminates the $15/mo equipment rental fee.".into(),
            ],
        },
        ProviderGuide {
            slug: "verizon".into(),
            name: "Verizon Wireless".into(),
            category: "Mobile & Internet".into(),
            cancel_url: "https://www.verizon.com/digital/nsa/secure/ui/acct/overview".into(),
            support_phone: Some("1-800-922-0204".into()),
            support_email: None,
            difficulty: "medium".into(),
            negotiable: true,
            avg_savings_pct: Some(20),
            steps: vec![
                "Generate a Number Transfer PIN in the My Verizon app (Account > Security) — this often triggers an automatic $10/line loyalty discount text within 24 hours.".into(),
                "Call 1-800-922-0204 or open live chat to ask about Loyalty Discounts and AutoPay savings.".into(),
            ],
            negotiation_tips: vec![
                "Generating a Number Transfer PIN frequently prompts Verizon to send a $10/mo per-line loyalty offer for 12 months.".into(),
                "Compare against MVNOs on Verizon's exact network (Visible $25/mo, US Mobile $25/mo) as leverage.".into(),
            ],
        },
        ProviderGuide {
            slug: "att".into(),
            name: "AT&T".into(),
            category: "Mobile & Internet".into(),
            cancel_url: "https://www.att.com/acctmgmt/overview".into(),
            support_phone: Some("1-800-288-2020".into()),
            support_email: None,
            difficulty: "hard".into(),
            negotiable: true,
            avg_savings_pct: Some(22),
            steps: vec![
                "Call 1-800-288-2020 and say 'Cancel' to reach the Loyalty & Retention desk.".into(),
                "Request a review of expired promotional discounts and ask for a Loyalty Bill Credit.".into(),
            ],
            negotiation_tips: vec![
                "Ask specifically for 'ongoing loyalty credits' rather than a one-time $10 courtesy credit.".into(),
            ],
        },
        ProviderGuide {
            slug: "spectrum".into(),
            name: "Spectrum".into(),
            category: "Internet & Cable".into(),
            cancel_url: "https://www.spectrum.net/support/manage-account/canceling-your-service".into(),
            support_phone: Some("1-833-267-6094".into()),
            support_email: None,
            difficulty: "hard".into(),
            negotiable: true,
            avg_savings_pct: Some(30),
            steps: vec![
                "Call 1-833-267-6094 and state 'Cancel internet service' to reach Retention.".into(),
                "State clearly that your promo rate expired and you're switching to a $50/mo 5G or fiber competitor.".into(),
            ],
            negotiation_tips: vec![
                "Spectrum Retention almost always has a $20–$30/mo 12-month promo tier available on request.".into(),
            ],
        },
        ProviderGuide {
            slug: "adobe".into(),
            name: "Adobe Creative Cloud".into(),
            category: "Software".into(),
            cancel_url: "https://account.adobe.com/plans".into(),
            support_phone: Some("1-800-833-6687".into()),
            support_email: None,
            difficulty: "hard".into(),
            negotiable: true,
            avg_savings_pct: Some(40),
            steps: vec![
                "Go to account.adobe.com/plans and click 'Manage Plan' > 'Cancel your plan'.".into(),
                "Watch for the 2–3 months free or 40% off retention offer shown during cancellation.".into(),
                "Tip to avoid early termination fees: switch to a different plan first (which starts a new 14-day refund window), then cancel within 14 days via support chat.".into(),
            ],
            negotiation_tips: vec![
                "Adobe routinely offers 35–50% off for a full year when you click through the cancel flow.".into(),
            ],
        },
        ProviderGuide {
            slug: "planet-fitness".into(),
            name: "Planet Fitness".into(),
            category: "Fitness".into(),
            cancel_url: "https://www.planetfitness.com/my-account/".into(),
            support_phone: None,
            support_email: None,
            difficulty: "hard".into(),
            negotiable: false,
            avg_savings_pct: None,
            steps: vec![
                "Check online cancellation first at planetfitness.com/my-account (now available in most states, especially if your club address is updated to California).".into(),
                "Otherwise cancel in person at your home club OR send a certified cancellation letter by the 10th of the month to stop the 17th billing cycle.".into(),
                "Request a written/emailed cancellation confirmation receipt immediately.".into(),
            ],
            negotiation_tips: vec![
                "Use our 'Formal Cancellation Letter' generator below if your home club still requires mail.".into(),
            ],
        },
        ProviderGuide {
            slug: "nytimes".into(),
            name: "NYTimes Digital".into(),
            category: "News".into(),
            cancel_url: "https://myaccount.nytimes.com/seg/subscription".into(),
            support_phone: Some("1-800-698-4637".into()),
            support_email: Some("customercare@nytimes.com".into()),
            difficulty: "medium".into(),
            negotiable: true,
            avg_savings_pct: Some(75),
            steps: vec![
                "Go to myaccount.nytimes.com/seg/subscription.".into(),
                "Click 'Cancel your subscription' — NYT will almost always offer $1/week ($4/month) for 12 months.".into(),
                "Accept the $4/mo retention rate or continue to confirm full cancellation.".into(),
            ],
            negotiation_tips: vec![
                "Never pay the $17–$25/mo renewal rate! Clicking Cancel almost always unlocks the $4/mo promo for another year.".into(),
            ],
        },
        ProviderGuide {
            slug: "dropbox".into(),
            name: "Dropbox Plus".into(),
            category: "Cloud Storage".into(),
            cancel_url: "https://www.dropbox.com/account/plan".into(),
            support_phone: None,
            support_email: None,
            difficulty: "easy".into(),
            negotiable: false,
            avg_savings_pct: None,
            steps: vec![
                "Visit dropbox.com/account/plan.".into(),
                "Scroll to the bottom and click 'Cancel plan'.".into(),
                "Your files remain accessible in read-only mode if over the free 2GB limit — migrate them to your primary cloud storage first.".into(),
            ],
            negotiation_tips: vec![
                "Consolidating iCloud+, Google One, and Dropbox into a single cloud plan eliminates $100–$140/yr in overlap.".into(),
            ],
        },
        ProviderGuide {
            slug: "icloud".into(),
            name: "Apple iCloud+".into(),
            category: "Cloud Storage".into(),
            cancel_url: "https://support.apple.com/en-us/108047".into(),
            support_phone: Some("1-800-275-2273".into()),
            support_email: None,
            difficulty: "easy".into(),
            negotiable: false,
            avg_savings_pct: None,
            steps: vec![
                "On iPhone/Mac: Settings > [Your Name] > iCloud > Manage Account Storage > Change Storage Plan.".into(),
                "Tap 'Downgrade Options' and choose the Free 5GB tier or a smaller plan.".into(),
            ],
            negotiation_tips: vec![
                "Check if you are paying for both Dropbox/Google One and iCloud+ and consolidate to one.".into(),
            ],
        },
        ProviderGuide {
            slug: "openai".into(),
            name: "ChatGPT Plus".into(),
            category: "AI & Productivity".into(),
            cancel_url: "https://chatgpt.com/#settings/Subscription".into(),
            support_phone: None,
            support_email: Some("support@openai.com".into()),
            difficulty: "easy".into(),
            negotiable: false,
            avg_savings_pct: None,
            steps: vec![
                "Open chatgpt.com and click your profile icon > Settings > Subscription.".into(),
                "Click 'Manage' > 'Cancel Plan'.".into(),
            ],
            negotiation_tips: vec![
                "Pause during low-usage months — your chat history remains intact on the free tier.".into(),
            ],
        },
        ProviderGuide {
            slug: "geico".into(),
            name: "GEICO Auto Insurance".into(),
            category: "Insurance".into(),
            cancel_url: "https://www.geico.com/information/aboutinsurance/auto/".into(),
            support_phone: Some("1-800-841-3000".into()),
            support_email: None,
            difficulty: "medium".into(),
            negotiable: true,
            avg_savings_pct: Some(18),
            steps: vec![
                "Get 2 competing quotes (Progressive, State Farm, or an independent broker) for identical coverage.".into(),
                "Call 1-800-841-3000 to ask for a policy re-rate, defensive driving/low-mileage discount, or bundling credit.".into(),
                "Only cancel after your replacement policy is active to avoid any coverage lapse.".into(),
            ],
            negotiation_tips: vec![
                "Updating annual mileage (especially for remote/hybrid workers) and raising collision deductible from $500 to $1,000 often cuts premiums 12–20%.".into(),
            ],
        },
        ProviderGuide {
            slug: "amazon-prime".into(),
            name: "Amazon Prime".into(),
            category: "Shopping".into(),
            cancel_url: "https://www.amazon.com/mc/pipelines/cancellation".into(),
            support_phone: Some("1-888-280-4331".into()),
            support_email: None,
            difficulty: "medium".into(),
            negotiable: false,
            avg_savings_pct: None,
            steps: vec![
                "Go to amazon.com/primecentral and click 'Manage Membership'.".into(),
                "Click 'Update, cancel and more' > 'End Membership' and click through the 2–3 confirmation screens.".into(),
            ],
            negotiation_tips: vec![
                "Amazon still offers free shipping on orders over $35 without Prime.".into(),
            ],
        },
        ProviderGuide {
            slug: "siriusxm".into(),
            name: "SiriusXM".into(),
            category: "Audio".into(),
            cancel_url: "https://care.siriusxm.com/".into(),
            support_phone: Some("1-866-635-2349".into()),
            support_email: None,
            difficulty: "hard".into(),
            negotiable: true,
            avg_savings_pct: Some(70),
            steps: vec![
                "Open live chat at care.siriusxm.com and type 'Cancel subscription'.".into(),
                "Decline the initial offer — SiriusXM routinely drops to $5–$6/month for 12 months.".into(),
            ],
            negotiation_tips: vec![
                "Never pay full $24/mo price — politely insist on the $5/month Music & Entertainment promo.".into(),
            ],
        },
    ]
}

pub fn match_provider_slug(merchant: &str) -> Option<String> {
    let m = merchant.to_lowercase();
    let mappings = [
        ("netflix", "netflix"),
        ("spotify", "spotify"),
        ("hulu", "hulu"),
        ("hbo", "max"),
        ("max", "max"),
        ("disney", "disney-plus"),
        ("comcast", "comcast-xfinity"),
        ("xfinity", "comcast-xfinity"),
        ("verizon", "verizon"),
        ("vzw", "verizon"),
        ("at&t", "att"),
        ("spectrum", "spectrum"),
        ("adobe", "adobe"),
        ("planet fitness", "planet-fitness"),
        ("nytimes", "nytimes"),
        ("new york times", "nytimes"),
        ("dropbox", "dropbox"),
        ("icloud", "icloud"),
        ("chatgpt", "openai"),
        ("openai", "openai"),
        ("geico", "geico"),
        ("amazon prime", "amazon-prime"),
        ("sirius", "siriusxm"),
    ];
    for (needle, slug) in mappings {
        if m.contains(needle) {
            // Avoid matching "max" inside "tj maxx" or "carmax"
            if needle == "max"
                && (m.contains("maxx") || m.contains("carmax") || m.contains("office"))
            {
                continue;
            }
            return Some(slug.to_string());
        }
    }
    None
}

fn fmt_dollars(cents: i64) -> String {
    let abs = cents.abs();
    format!("${}.{:02}", abs / 100, abs % 100)
}

pub fn generate_script(req: &GenerateScriptRequest) -> GeneratedScriptResponse {
    let provider = req.provider_name.trim();
    let customer = req
        .customer_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("[Your Full Name]");
    let email = req
        .account_email
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("[your-email@example.com]");
    let d = Date::today_utc();
    let today = format!("{} {}, {}", d.month_long(), d.day, d.year);

    let curr_str = req
        .current_monthly_cents
        .map(fmt_dollars)
        .unwrap_or_else(|| "$[Current Rate]".into());
    let prev_str = req.previous_monthly_cents.map(fmt_dollars);
    let competitor = req
        .competitor_offer
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("a competing service offering a significantly lower rate");
    let reason = req
        .reason
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("I am auditing my recurring expenses and no longer need this plan");

    let guide = match_provider_slug(provider)
        .and_then(|slug| provider_directory().into_iter().find(|g| g.slug == slug));
    let support_email = guide.as_ref().and_then(|g| g.support_email.clone());

    match req.mode.as_str() {
        "cancel_letter" => {
            let subject = format!("Written Notice of Membership Cancellation — {}", provider);
            let body = format!(
                "{today}\n\nTo: {provider} Billing & Membership Cancellation Department\n\nRe: Formal Cancellation Request — {customer} ({email})\n\nTo Whom It May Concern,\n\nPlease accept this letter as formal written notice that I am canceling my {provider} membership/subscription (currently billed at {curr_str}/month) effective immediately, or at the end of the current paid billing cycle.\n\nPlease ensure that:\n1. All recurring automatic charges to my payment method are permanently stopped.\n2. No renewal or early-termination fees are assessed after this notice.\n3. Written confirmation of cancellation, including a confirmation number and final billing date, is sent to {email}.\n\nSincerely,\n\n{customer}\nAccount Email: {email}\nDate: {today}"
            );
            GeneratedScriptResponse {
                subject,
                body,
                mailto_url: None,
                checklist: vec![
                    "Sign and date the printed letter if sending by mail.".into(),
                    "For gyms (e.g. Planet Fitness), send via USPS Certified Mail with Return Receipt.".into(),
                    "Keep a photo of the signed letter and receipt in case of a future chargeback dispute.".into(),
                ],
            }
        }
        "negotiate_phone" => {
            let hike_line = if let Some(prev) = prev_str {
                format!(
                    "I noticed my bill recently went up from {} to {} per month.",
                    prev, curr_str
                )
            } else {
                format!("I'm currently paying {} per month.", curr_str)
            };
            let subject = format!("Bill Negotiation Phone Script — {}", provider);
            let body = format!(
                "STEP 1 — REACH RETENTION\n\"Hi, I've been a loyal {provider} customer, and I'm calling to cancel my service unless we can lower my monthly bill. Could you please transfer me to your Customer Retention / Loyalty team?\"\n\nSTEP 2 — STATE THE ANCHOR\n\"Thanks for taking my call. {hike_line} I just reviewed my annual budget and I have an offer from {competitor}. I'd prefer to stay with {provider}, so what promotional or loyalty rate can you apply to match that today?\"\n\nSTEP 3 — HANDLE PUSHBACK (IF FIRST OFFER IS WEAK)\n\"I appreciate you checking, but that's still above my target budget. Are there any 12-month loyalty credits, AutoPay discounts, or unadvertised retention tiers available? Otherwise, let's go ahead and schedule cancellation for the end of my billing cycle.\"\n\nSTEP 4 — LOCK IT IN\n\"Before we wrap up, could you confirm: (1) my exact new monthly total including taxes/fees, (2) how many months the promo lasts, (3) that there's no new contract/ETF, and (4) the confirmation number?\"\n\nTarget Call Notes:\n• Current Rate: {curr_str}/mo\n• Competitor Leverage: {competitor}\n• Account: {customer} ({email})"
            );
            let mut checklist = vec![
                "Call Tuesday–Thursday morning for shortest wait times.".into(),
                "Always stay polite and friendly — retention agents have discretionary credit codes.".into(),
                "Write down the agent's name, confirmation number, and promo expiration date.".into(),
                "Log your new rate in OrbitMoney to track your Annual Savings!".into(),
            ];
            if let Some(g) = &guide {
                if let Some(phone) = &g.support_phone {
                    checklist.insert(0, format!("Direct support number: {}", phone));
                }
            }
            GeneratedScriptResponse {
                subject,
                body,
                mailto_url: None,
                checklist,
            }
        }
        _ => {
            // cancel_email
            let subject = format!("Cancellation Request — {} Account ({})", provider, email);
            let body = format!(
                "Hello {provider} Support Team,\n\nI would like to cancel my {provider} subscription effective immediately (or at the close of my current billing period).\n\nAccount Holder: {customer}\nAccount Email: {email}\nCurrent Charge: {curr_str}/month\nReason: {reason}\n\nPlease confirm in writing that my subscription has been canceled and that no further recurring charges will be billed to my payment method.\n\nThank you,\n{customer}"
            );
            let mailto = support_email.map(|to| {
                format!(
                    "mailto:{}?subject={}&body={}",
                    to,
                    urlencoding_simple(&subject),
                    urlencoding_simple(&body)
                )
            });
            GeneratedScriptResponse {
                subject,
                body,
                mailto_url: mailto,
                checklist: vec![
                    "Verify you receive a written cancellation confirmation email.".into(),
                    "Mark the subscription as 'Canceled' in OrbitMoney to track your annual savings.".into(),
                    "Check your next credit card/bank statement to confirm auto-billing stopped.".into(),
                ],
            }
        }
    }
}

fn urlencoding_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            b'\n' => out.push_str("%0A"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}
