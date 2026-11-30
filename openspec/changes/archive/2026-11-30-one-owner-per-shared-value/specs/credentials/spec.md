## MODIFIED Requirements

### Requirement: Secrets are released per call
A Trait SHALL obtain a secret only by sending `core.request` with method `secret.get`, params
`{ provider }`, during one of its calls; a condition's or loop's model decision SHALL do the
same during its own call. The routing module SHALL send `secret.get` with no `provider` during
a routing request, and gets the Typesafe key. On success the result SHALL be `{ value }`. The
sidecar SHALL hold the value only for that call or request and SHALL NOT reuse it in another,
even within the same run.

#### Scenario: Secret for a declared provider
- **WHEN** a running Trait that declares provider `dummy` requests the `dummy` secret and the
  core's secret source has one
- **THEN** the response carries the secret value

#### Scenario: Each call asks again
- **WHEN** the same Trait runs twice
- **THEN** each call sends its own `secret.get` request

#### Scenario: Two Steps of one run
- **WHEN** Investigator's *Plan* and *Refute* Steps run in one run
- **THEN** each of their calls sends its own `secret.get` request

#### Scenario: Routing request
- **WHEN** a routing request sends `secret.get` with no provider
- **THEN** the core answers with the saved Typesafe key, and refuses any named provider with
  `secret_not_allowed`
