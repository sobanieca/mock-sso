#!/usr/bin/env bash
# Runs every sign-in flow against a running mock-sso and checks the answers:
# discovery, JWKS, the code flow with PKCE, the ID token signature, UserInfo,
# refresh, introspection, revocation, client credentials, the implicit and
# form_post responses, third-party initiated OIDC login, SAML over the Redirect
# and POST bindings, IdP-initiated SAML, the signatures of the SAML response, cancelled sign-ins, and a SAML
# response edited on the login page.
#
# Usage: scripts/smoke-test.sh [base-url]     (default http://localhost:9090)
#
# The base URL is the one mock-sso prints: http://localhost:<port>, or the
# --tunnel URL to check that the tunnel works end to end, followed by
# /<secret> with --auth.
# Needs curl, openssl and python3. With xmlsec1 installed, it also checks the
# SAML signatures with xmlsec.

set -euo pipefail

BASE="${1:-http://localhost:9090}"
BASE="${BASE%/}"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  GREEN=$'\033[32m' RED=$'\033[31m' DIM=$'\033[2m' RESET=$'\033[0m'
else
  GREEN='' RED='' DIM='' RESET=''
fi

PASSED=0
FAILED=0

pass() {
  PASSED=$((PASSED + 1))
  echo "${GREEN}✓${RESET} $1"
}

fail() {
  FAILED=$((FAILED + 1))
  echo "${RED}✗ $1${RESET}"
  if [ -n "${2:-}" ]; then
    echo "${DIM}  $2${RESET}"
  fi
}

# check <description> <command...>: passes when the command succeeds.
check() {
  local description="$1"
  shift
  local output
  if output="$("$@" 2>&1)"; then
    pass "$description"
  else
    fail "$description" "$output"
  fi
}

for tool in curl openssl python3; do
  if ! command -v "$tool" > /dev/null; then
    echo "${RED}$tool is needed to run the smoke test${RESET}"
    exit 1
  fi
done

# py <script> [args...]: python in isolated mode, so nothing next to the
# script is imported.
py() {
  python3 -I -c "$@"
}

# json <file> <python expression of d>
json() {
  py 'import json,sys; d=json.load(open(sys.argv[1])); v=eval(sys.argv[2]); print(v if isinstance(v,str) else json.dumps(v))' "$1" "$2"
}

b64url_decode() {
  py 'import base64,sys; s=sys.argv[1]; sys.stdout.buffer.write(base64.urlsafe_b64decode(s+"="*(-len(s)%4)))' "$1"
}

b64url() {
  openssl base64 -A | tr '+/' '-_' | tr -d '='
}

# location <url>: the Location header of a request that is not followed.
location() {
  curl -s -o /dev/null -w '%{redirect_url}' "$@"
}

# finish <login page url> <json body> <out file>: completes a sign-in on the
# login API, as the login page does when a user is picked.
finish() {
  local id="${1##*request=}"
  curl -sf "$BASE/api/logins/$id" -o "$WORK/login-request.json"
  curl -sf -X POST "$BASE/api/logins/$id" -H 'content-type: application/json' -d "$2" -o "$3"
}

query_param() {
  py 'import sys,urllib.parse as u; p=u.urlsplit(sys.argv[1]); q=u.parse_qs(p.query or p.fragment); print(q.get(sys.argv[2],[""])[0])' "$1" "$2"
}

USER_JSON='{"user":{"email":"ada.lovelace@example.com","name":"Ada Lovelace","attributes":{"groups":["admins","devs"],"department":"R&D <lab>"}}}'

echo "mock-sso smoke test against $BASE"
echo

# --- Server ------------------------------------------------------------------

if ! curl -sf "$BASE/api/info" -o "$WORK/info.json"; then
  echo "${RED}mock-sso does not answer at $BASE - start it first, e.g. mock-sso -p 9090${RESET}"
  exit 1
fi
pass "server info answers (mock-sso $(json "$WORK/info.json" 'd["version"]'))"

# With --auth, $BASE/ sets the cookie of the secret and redirects to /.
check "the setup page is served" \
  bash -c "curl -sfL -c /dev/null '$BASE/' | grep -q '<div id=\"app\">'"

# --- OpenID Connect discovery and keys --------------------------------------

curl -sf "$BASE/.well-known/openid-configuration" -o "$WORK/discovery.json"
check "discovery names $BASE as the issuer" \
  test "$(json "$WORK/discovery.json" 'd["issuer"]')" = "$BASE"
check "discovery lists every endpoint under the issuer" \
  py 'import json,sys
d=json.load(open(sys.argv[1]))
keys=["authorization_endpoint","token_endpoint","userinfo_endpoint","jwks_uri","end_session_endpoint"]
bad=[k for k in keys if not d[k].startswith(sys.argv[2]+"/")]
assert not bad, bad' "$WORK/discovery.json" "$BASE"

curl -sf "$BASE/oidc/jwks" -o "$WORK/jwks.json"
KID="$(json "$WORK/jwks.json" 'd["keys"][0]["kid"]')"
{
  echo '-----BEGIN CERTIFICATE-----'
  json "$WORK/jwks.json" 'd["keys"][0]["x5c"][0]' | fold -w 64
  echo '-----END CERTIFICATE-----'
} > "$WORK/cert.pem"
openssl x509 -in "$WORK/cert.pem" -noout -pubkey > "$WORK/public.pem"
check "the JWKS certificate is a valid self-signed certificate" \
  openssl verify -CAfile "$WORK/cert.pem" "$WORK/cert.pem"
check "the JWKS modulus is the key of the certificate" \
  py 'import json,sys,base64
d=json.load(open(sys.argv[1]))["keys"][0]
n=base64.urlsafe_b64decode(d["n"]+"="*(-len(d["n"])%4)).hex().upper().lstrip("0")
assert n==sys.argv[2].split("=")[1].lstrip("0"), "modulus differs"' \
  "$WORK/jwks.json" "$(openssl x509 -in "$WORK/cert.pem" -noout -modulus)"

# verify_jwt <token> <name>: checks the RS256 signature with openssl and saves
# the claims to $WORK/<name>.json.
verify_jwt() {
  local token="$1" name="$2"
  local header payload signature
  IFS=. read -r header payload signature <<< "$token"
  printf '%s.%s' "$header" "$payload" > "$WORK/$name.input"
  b64url_decode "$signature" > "$WORK/$name.sig"
  b64url_decode "$payload" > "$WORK/$name.json"
  b64url_decode "$header" > "$WORK/$name.header.json"
  openssl dgst -sha256 -verify "$WORK/public.pem" -signature "$WORK/$name.sig" "$WORK/$name.input" > /dev/null \
    && test "$(json "$WORK/$name.header.json" 'd["alg"]+" "+d["kid"]')" = "RS256 $KID"
}

# --- Authorization code with PKCE -------------------------------------------

VERIFIER="$(openssl rand 32 | b64url)"
CHALLENGE="$(printf '%s' "$VERIFIER" | openssl dgst -sha256 -binary | b64url)"
STATE="state-$RANDOM"
NONCE="nonce-$RANDOM"
REDIRECT_URI="http://localhost:3000/callback"
AUTHORIZE="$BASE/oidc/authorize?client_id=smoke-app&redirect_uri=$REDIRECT_URI&response_type=code&scope=openid%20profile%20email%20offline_access&state=$STATE&nonce=$NONCE&code_challenge=$CHALLENGE&code_challenge_method=S256"

LOGIN="$(location "$AUTHORIZE")"
check "the authorization request goes to the login page" \
  bash -c "[[ '$LOGIN' == */login?request=* ]]"
finish "$LOGIN" "$USER_JSON" "$WORK/oidc-delivery.json"
check "the login page shows the client" \
  test "$(json "$WORK/login-request.json" 'd["protocol"]+" "+d["app"]')" = "oidc smoke-app"
CALLBACK="$(json "$WORK/oidc-delivery.json" 'd["redirect"]')"
CODE="$(query_param "$CALLBACK" code)"
check "the sign-in redirects back with a code and the state" \
  bash -c "[[ '$CALLBACK' == $REDIRECT_URI?* && -n '$CODE' && '$(query_param "$CALLBACK" state)' == '$STATE' ]]"

check "a wrong code_verifier is refused" \
  bash -c "curl -s -o /dev/null -w '%{http_code}' -u smoke-app:secret -d grant_type=authorization_code -d code='$CODE' -d redirect_uri='$REDIRECT_URI' -d code_verifier=wrong '$BASE/oidc/token' | grep -q 400"

# The failed attempt above used the code up: sign in again.
LOGIN="$(location "$AUTHORIZE")"
finish "$LOGIN" "$USER_JSON" "$WORK/oidc-delivery.json"
CODE="$(query_param "$(json "$WORK/oidc-delivery.json" 'd["redirect"]')" code)"
curl -sf -u smoke-app:secret \
  -d grant_type=authorization_code -d code="$CODE" -d redirect_uri="$REDIRECT_URI" -d code_verifier="$VERIFIER" \
  "$BASE/oidc/token" -o "$WORK/tokens.json"
pass "the code is exchanged for tokens with PKCE"

check "a code works once" \
  bash -c "curl -s -o /dev/null -w '%{http_code}' -u smoke-app:secret -d grant_type=authorization_code -d code='$CODE' -d code_verifier='$VERIFIER' '$BASE/oidc/token' | grep -q 400"

ID_TOKEN="$(json "$WORK/tokens.json" 'd["id_token"]')"
ACCESS_TOKEN="$(json "$WORK/tokens.json" 'd["access_token"]')"
REFRESH_TOKEN="$(json "$WORK/tokens.json" 'd["refresh_token"]')"
check "the ID token signature verifies with the JWKS key" verify_jwt "$ID_TOKEN" id-token
check "the ID token has the issuer, audience, nonce and user" \
  py 'import json,sys,time
d=json.load(open(sys.argv[1]))
assert d["iss"]==sys.argv[2], d["iss"]
assert d["aud"]=="smoke-app", d["aud"]
assert d["nonce"]==sys.argv[3], d.get("nonce")
assert d["exp"]>time.time(), "expired"
assert d["sub"]=="ada.lovelace@example.com" and d["email_verified"] is True
assert d["given_name"]=="Ada" and d["family_name"]=="Lovelace"
assert d["groups"]==["admins","devs"] and d["department"]=="R&D <lab>"' \
  "$WORK/id-token.json" "$BASE" "$NONCE"
check "at_hash matches the access token" \
  test "$(json "$WORK/id-token.json" 'd["at_hash"]')" = "$(printf '%s' "$ACCESS_TOKEN" | openssl dgst -sha256 -binary | head -c 16 | b64url)"
check "the access token signature verifies" verify_jwt "$ACCESS_TOKEN" access-token

curl -sf -H "Authorization: Bearer $ACCESS_TOKEN" "$BASE/oidc/userinfo" -o "$WORK/userinfo.json"
check "UserInfo returns the user" \
  test "$(json "$WORK/userinfo.json" 'd["email"]+" "+",".join(d["groups"])')" = "ada.lovelace@example.com admins,devs"
check "UserInfo refuses a forged token" \
  bash -c "curl -s -o /dev/null -w '%{http_code}' -H 'Authorization: Bearer ${ACCESS_TOKEN%??????}AAAAAA' '$BASE/oidc/userinfo' | grep -q 401"

curl -sf -d grant_type=refresh_token -d refresh_token="$REFRESH_TOKEN" -d client_id=smoke-app \
  "$BASE/oidc/token" -o "$WORK/refreshed.json"
check "the refresh token gives a new signed ID token" \
  verify_jwt "$(json "$WORK/refreshed.json" 'd["id_token"]')" refreshed-id-token

curl -sf -d token="$ACCESS_TOKEN" "$BASE/oidc/introspect" -o "$WORK/introspect.json"
check "introspection reports the access token as active" \
  test "$(json "$WORK/introspect.json" 'str(d["active"])')" = "True"
curl -sf -d token="$REFRESH_TOKEN" "$BASE/oidc/revoke" -o /dev/null
check "a revoked refresh token stops working" \
  bash -c "curl -s -o /dev/null -w '%{http_code}' -d grant_type=refresh_token -d refresh_token='$REFRESH_TOKEN' '$BASE/oidc/token' | grep -q 400"

curl -sf -u backend:secret -d grant_type=client_credentials -d scope=api "$BASE/oidc/token" -o "$WORK/client.json"
check "client credentials give a token for the client" \
  bash -c "$(declare -f verify_jwt b64url_decode json py); WORK='$WORK' KID='$KID' verify_jwt '$(json "$WORK/client.json" 'd["access_token"]')' client-token && test \"\$(json '$WORK/client-token.json' 'd[\"sub\"]')\" = backend"

curl -sf -d grant_type=password -d username=grace@example.com -d password=anything -d client_id=cli \
  "$BASE/oidc/token" -o "$WORK/password.json"
check "the password grant signs in any email" \
  bash -c "test \"\$(python3 -I -c 'import json,sys,base64; t=json.load(open(sys.argv[1]))[\"access_token\"].split(\".\")[1]; print(json.loads(base64.urlsafe_b64decode(t+\"=\"*(-len(t)%4)))[\"email\"])' '$WORK/password.json')\" = grace@example.com"

# --- Implicit, hybrid and form_post -------------------------------------------

LOGIN="$(location "$BASE/oidc/authorize?client_id=spa&redirect_uri=$REDIRECT_URI&response_type=id_token%20token&nonce=n1&state=s1")"
finish "$LOGIN" "$USER_JSON" "$WORK/implicit.json"
IMPLICIT="$(json "$WORK/implicit.json" 'd["redirect"]')"
check "the implicit flow returns tokens in the fragment" \
  bash -c "[[ '$IMPLICIT' == $REDIRECT_URI#*id_token=*access_token=* || '$IMPLICIT' == $REDIRECT_URI#*access_token=*id_token=* ]]"

LOGIN="$(location "$BASE/oidc/authorize?client_id=web&redirect_uri=$REDIRECT_URI&response_type=code%20id_token&response_mode=form_post&nonce=n2&state=s2")"
finish "$LOGIN" "$USER_JSON" "$WORK/form-post.json"
check "form_post posts the code and the ID token to the redirect URI" \
  py 'import json,sys
d=json.load(open(sys.argv[1]))["post"]
assert d["action"]==sys.argv[2]
assert {"code","id_token","state"} <= set(d["fields"]), d["fields"].keys()' "$WORK/form-post.json" "$REDIRECT_URI"

LOGIN="$(location "$BASE/oidc/authorize?client_id=app&redirect_uri=$REDIRECT_URI&state=s3")"
finish "$LOGIN" '{"cancel":true}' "$WORK/cancel.json"
check "a cancelled sign-in returns access_denied" \
  test "$(query_param "$(json "$WORK/cancel.json" 'd["redirect"]')" error)" = "access_denied"

LOGIN="$(location "$BASE/oidc/authorize?client_id=app&redirect_uri=$REDIRECT_URI&state=s4")"
finish "$LOGIN" '{"error":{"code":"consent_required","message":"Ask again"}}' "$WORK/oidc-error.json"
check "an error chosen on the login page is sent with its description" \
  test "$(query_param "$(json "$WORK/oidc-error.json" 'd["redirect"]')" error)/$(query_param "$(json "$WORK/oidc-error.json" 'd["redirect"]')" error_description)" = "consent_required/Ask again"

check "a request without redirect_uri ends on the error page" \
  bash -c "[[ '$(location "$BASE/oidc/authorize?client_id=app")' == */error?message=* ]]"
check "logout returns to post_logout_redirect_uri with the state" \
  test "$(location "$BASE/oidc/logout?post_logout_redirect_uri=$REDIRECT_URI&state=bye")" = "$REDIRECT_URI?state=bye"

# --- SAML 2.0 ----------------------------------------------------------------

curl -sf "$BASE/saml/metadata" -o "$WORK/metadata.xml"
check "the metadata names the entity ID, the SSO URL and the certificate" \
  py 'import sys,xml.etree.ElementTree as E
ns={"md":"urn:oasis:names:tc:SAML:2.0:metadata","ds":"http://www.w3.org/2000/09/xmldsig#"}
r=E.parse(sys.argv[1]).getroot()
assert r.get("entityID")==sys.argv[2]+"/saml/metadata"
locations={s.get("Location") for s in r.iter("{%s}SingleSignOnService"%ns["md"])}
assert locations=={sys.argv[2]+"/saml/sso"}, locations
cert=r.find(".//ds:X509Certificate",ns).text
assert cert==open(sys.argv[3]).read().replace("\n","").replace("-----BEGIN CERTIFICATE-----","").replace("-----END CERTIFICATE-----","")' \
  "$WORK/metadata.xml" "$BASE" "$WORK/cert.pem"

REQUEST_ID="_smoke$RANDOM$RANDOM"
INITIATED="$(location "$BASE/oidc/initiate-login?initiate_login_uri=http%3A%2F%2Flocalhost%3A3000%2Flogin&login_hint=ada%40example.com")"
check "a third-party initiated login sends iss and the login hint to the app" \
  test "$INITIATED" = "http://localhost:3000/login?iss=$(py 'import sys,urllib.parse; print(urllib.parse.quote(sys.argv[1], safe=""))' "$BASE")&login_hint=ada%40example.com"

ACS="http://localhost:3000/saml/acs"
SP="urn:smoke:sp"
SAML_REQUEST="$(py 'import sys,zlib,base64,urllib.parse
xml=("<samlp:AuthnRequest xmlns:samlp=\"urn:oasis:names:tc:SAML:2.0:protocol\" xmlns:saml=\"urn:oasis:names:tc:SAML:2.0:assertion\" ID=\"%s\" Version=\"2.0\" IssueInstant=\"2026-01-01T00:00:00Z\" AssertionConsumerServiceURL=\"%s\" ProtocolBinding=\"urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST\"><saml:Issuer>%s</saml:Issuer><samlp:NameIDPolicy Format=\"urn:oasis:names:tc:SAML:2.0:nameid-format:persistent\"/></samlp:AuthnRequest>")%tuple(sys.argv[1:4])
c=zlib.compressobj(9,zlib.DEFLATED,-15); raw=c.compress(xml.encode())+c.flush()
print(urllib.parse.quote(base64.b64encode(raw).decode(),safe=""))' "$REQUEST_ID" "$ACS" "$SP")"

LOGIN="$(location "$BASE/saml/sso?SAMLRequest=$SAML_REQUEST&RelayState=relay-1")"
check "the AuthnRequest (Redirect binding) goes to the login page" \
  bash -c "[[ '$LOGIN' == */login?request=* ]]"
finish "$LOGIN" '{"user":{"email":"ada.lovelace@example.com","sub":"ada-1","name":"Ada Lovelace","attributes":{"groups":["admins","devs"]}}}' "$WORK/saml-delivery.json"
check "the login page shows the service provider" \
  test "$(json "$WORK/login-request.json" 'd["protocol"]+" "+d["app"]')" = "saml $SP"
check "the response is posted to the ACS URL with the RelayState" \
  test "$(json "$WORK/saml-delivery.json" 'd["post"]["action"]+" "+d["post"]["fields"]["RelayState"]')" = "$ACS relay-1"
json "$WORK/saml-delivery.json" 'd["post"]["fields"]["SAMLResponse"]' | openssl base64 -d -A > "$WORK/response.xml"

check "the response answers the request with the user" \
  py 'import sys,xml.etree.ElementTree as E
p="{urn:oasis:names:tc:SAML:2.0:protocol}"; a="{urn:oasis:names:tc:SAML:2.0:assertion}"
r=E.parse(sys.argv[1]).getroot()
assert r.get("InResponseTo")==sys.argv[2] and r.get("Destination")==sys.argv[3]
assert r.find(p+"Status/"+p+"StatusCode").get("Value").endswith(":Success")
assert r.find(a+"Issuer").text==sys.argv[5]+"/saml/metadata"
s=r.find(a+"Assertion")
assert s.find(f"{a}Subject/{a}NameID").text=="ada-1", "persistent NameID is the sub"
assert s.find(f"{a}Conditions/{a}AudienceRestriction/{a}Audience").text==sys.argv[4]
attrs={x.get("Name"):[v.text for v in x] for x in s.iter(a+"Attribute")}
assert attrs["groups"]==["admins","devs"] and attrs["email"]==["ada.lovelace@example.com"], attrs' \
  "$WORK/response.xml" "$REQUEST_ID" "$ACS" "$SP" "$BASE"

# verify_saml_signature <xml file> <element name>: recomputes the digest of
# the element without its signature and checks SignatureValue with openssl.
# mock-sso writes canonical XML, so the text is its own canonical form.
verify_saml_signature() {
  py 'import sys,re,hashlib,base64
xml=open(sys.argv[1]).read(); name=sys.argv[2]
start=xml.index("<"+name+" "); end=xml.index("</"+name+">",start)+len(name)+3
element=xml[start:end]
sig_start=element.index("<ds:Signature "); sig_end=element.index("</ds:Signature>")+len("</ds:Signature>")
signature=element[sig_start:sig_end]
unsigned=element[:sig_start]+element[sig_end:]
digest=re.search("<ds:DigestValue>([^<]+)</ds:DigestValue>",signature).group(1)
assert base64.b64encode(hashlib.sha256(unsigned.encode()).digest()).decode()==digest, "digest differs"
ref=re.search("<ds:Reference URI=\"#([^\"]+)\"",signature).group(1)
assert re.match("<"+name+" [^>]*ID=\""+re.escape(ref)+"\"",element), "reference points elsewhere"
signed_info=re.search("<ds:SignedInfo>.*</ds:SignedInfo>",signature).group(0)
open(sys.argv[3],"w").write(signed_info.replace("<ds:SignedInfo>","<ds:SignedInfo xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\">",1))
open(sys.argv[4],"wb").write(base64.b64decode(re.search("<ds:SignatureValue>([^<]+)<",signature).group(1)))' \
    "$1" "$2" "$WORK/signed-info.xml" "$WORK/signed-info.sig" \
    && openssl dgst -sha256 -verify "$WORK/public.pem" -signature "$WORK/signed-info.sig" "$WORK/signed-info.xml" > /dev/null
}

check "the response signature verifies (digest and RSA-SHA256)" verify_saml_signature "$WORK/response.xml" samlp:Response
py 'import sys
xml=open(sys.argv[1]).read()
start=xml.index("<saml:Assertion "); end=xml.index("</saml:Assertion>")+len("</saml:Assertion>")
open(sys.argv[2],"w").write(xml[start:end])' "$WORK/response.xml" "$WORK/assertion.xml"
check "the assertion signature verifies (digest and RSA-SHA256)" verify_saml_signature "$WORK/assertion.xml" saml:Assertion

if command -v xmlsec1 > /dev/null; then
  check "xmlsec1 verifies the response signature" \
    xmlsec1 --verify --pubkey-cert-pem "$WORK/cert.pem" --id-attr:ID urn:oasis:names:tc:SAML:2.0:protocol:Response "$WORK/response.xml"
else
  echo "${DIM}- xmlsec1 is not installed: skipping the check of the signatures with xmlsec${RESET}"
fi

SAML_POST_REQUEST="$(py 'import sys,base64
xml=("<samlp:AuthnRequest xmlns:samlp=\"urn:oasis:names:tc:SAML:2.0:protocol\" ID=\"_post1\" Version=\"2.0\" AssertionConsumerServiceURL=\"%s\"><saml:Issuer xmlns:saml=\"urn:oasis:names:tc:SAML:2.0:assertion\">%s</saml:Issuer></samlp:AuthnRequest>")%tuple(sys.argv[1:3])
print(base64.b64encode(xml.encode()).decode())' "$ACS" "$SP")"
LOGIN="$(location --data-urlencode "SAMLRequest=$SAML_POST_REQUEST" "$BASE/saml/sso")"
check "the AuthnRequest over the POST binding goes to the login page" \
  bash -c "[[ '$LOGIN' == */login?request=* ]]"

LOGIN="$(location "$BASE/saml/idp-initiated?acs=$ACS&audience=$SP")"
finish "$LOGIN" "$USER_JSON" "$WORK/idp.json"
json "$WORK/idp.json" 'd["post"]["fields"]["SAMLResponse"]' | openssl base64 -d -A > "$WORK/idp-response.xml"
check "an IdP-initiated sign-in posts a signed response with no InResponseTo" \
  bash -c "! grep -q InResponseTo '$WORK/idp-response.xml' && $(declare -f verify_saml_signature py); WORK='$WORK' verify_saml_signature '$WORK/idp-response.xml' samlp:Response"

LOGIN="$(location "$BASE/saml/sso?SAMLRequest=$SAML_REQUEST")"
finish "$LOGIN" '{"cancel":true}' "$WORK/saml-cancel.json"
check "a cancelled SAML sign-in returns the AuthnFailed status" \
  bash -c "json() { $(declare -f json | tail -n +2); }; py() { python3 -I -c \"\$@\"; }; json '$WORK/saml-cancel.json' 'd[\"post\"][\"fields\"][\"SAMLResponse\"]' | openssl base64 -d -A | grep -q 'status:AuthnFailed'"

LOGIN="$(location "$BASE/saml/idp-initiated?acs=$ACS&audience=$SP")"
finish "$LOGIN" '{"error":{"code":"RequestDenied","message":"Not here"}}' "$WORK/saml-error.json"
json "$WORK/saml-error.json" 'd["post"]["fields"]["SAMLResponse"]' | openssl base64 -d -A > "$WORK/saml-error.xml"
check "a SAML error chosen on the login page is a signed status with its message" \
  bash -c "grep -q 'status:Responder\"><samlp:StatusCode Value=\"urn:oasis:names:tc:SAML:2.0:status:RequestDenied' '$WORK/saml-error.xml' && grep -q '<samlp:StatusMessage>Not here</samlp:StatusMessage>' '$WORK/saml-error.xml' && $(declare -f verify_saml_signature py); WORK='$WORK' verify_saml_signature '$WORK/saml-error.xml' samlp:Response"

check "a used sign-in cannot be finished twice" \
  bash -c "curl -s -o /dev/null -w '%{http_code}' -X POST -H 'content-type: application/json' -d '{\"cancel\":true}' '$BASE/api/logins/${LOGIN##*request=}' | grep -q 404"

LOGIN="$(location "$BASE/saml/idp-initiated?acs=$ACS&audience=$SP")"
curl -sf -X POST "$BASE/api/logins/${LOGIN##*request=}" -H 'content-type: application/json' \
  -d "${USER_JSON%\}},\"draft\":true}" -o "$WORK/saml-draft.json"
py 'import json,sys
d=json.load(open(sys.argv[1]))["draft"]
d["xml"]=d["xml"].replace(">ada.lovelace@example.com</saml:NameID>",">edited@example.com</saml:NameID>")
print(json.dumps({"response":d}))' "$WORK/saml-draft.json" > "$WORK/saml-edited-body.json"
curl -sf -X POST "$BASE/api/logins/${LOGIN##*request=}" -H 'content-type: application/json' \
  --data-binary "@$WORK/saml-edited-body.json" -o "$WORK/saml-edited.json"
json "$WORK/saml-edited.json" 'd["post"]["fields"]["SAMLResponse"]' | openssl base64 -d -A > "$WORK/saml-edited.xml"
check "a SAML response edited on the login page is signed as edited" \
  bash -c "grep -q '>edited@example.com</saml:NameID>' '$WORK/saml-edited.xml' && $(declare -f verify_saml_signature py); WORK='$WORK' verify_saml_signature '$WORK/saml-edited.xml' samlp:Response"

echo
if [ "$FAILED" -eq 0 ]; then
  echo "${GREEN}All $PASSED checks passed${RESET}"
else
  echo "${RED}$FAILED of $((PASSED + FAILED)) checks failed${RESET}"
  exit 1
fi
