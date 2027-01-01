#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
"""The signed messages S/MIME's tests read (`crates/sioul-core/tests/fixtures/smime`).

Makes an e-mail authority, one between, and certificates of invented people at
example.org with Python's `cryptography`, signs messages with `openssl cms` in each
form mail programs write, and checks each good one with `openssl cms -verify`:
OpenSSL is the judge Sioul is held to. The keys are thrown away. With `own`, makes only what
is encrypted to an invented person and that person's `.p12` files (`smime/own`), whose
password is PASSWORD. With `self`, makes only what someone who made their own certificate
signs (`openssl req -x509`), and what a certificate they gave signs. Run by hand, never by the tests.
"""

import datetime as dt
import subprocess
import sys
import tempfile
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec, rsa
from cryptography.x509.oid import ExtendedKeyUsageOID, NameOID

OUT = Path(__file__).resolve().parent.parent / "crates/sioul-core/tests/fixtures/smime"
TMP = Path(tempfile.mkdtemp())
BODY = "Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 8bit\r\n\r\nLe rendez-vous est à 14:00.\r\nÀ demain.\r\n"
HEAD = "Received: from mail.example.org by mx.example.net; Wed, 30 Sep 2026 09:00:00 +0000\r\nFrom: {sender}\r\nTo: Noa <noa@example.net>\r\nSubject: Rendez-vous\r\nMessage-ID: <{name}@example.org>\r\nDate: Wed, 30 Sep 2026 10:59:00 +0200\r\n"
JANE = "Jeanne Martin <jeanne@example.org>"


def day(text):
    return dt.datetime.fromisoformat(text).replace(tzinfo=dt.timezone.utc)


def key(kind="rsa"):
    if kind == "p256":
        return ec.generate_private_key(ec.SECP256R1())
    if kind == "p384":
        return ec.generate_private_key(ec.SECP384R1())
    return rsa.generate_private_key(65537, 1024 if kind == "rsa1024" else 2048)


def named(common, organisation=None):
    parts = [x509.NameAttribute(NameOID.COMMON_NAME, common)]
    if organisation:
        parts.insert(0, x509.NameAttribute(NameOID.ORGANIZATION_NAME, organisation))
    return parts


def make(name, subject, private, issuer, *, email=None, legacy=None, usage=ExtendedKeyUsageOID.EMAIL_PROTECTION, start="2020-01-01", end="2099-01-01", policy=None, ca=False, only=None):
    """A certificate, written beside its key; `issuer`: (its certificate, its key), or None for itself."""
    if legacy:
        subject = subject + [x509.NameAttribute(NameOID.EMAIL_ADDRESS, legacy)]
    build = x509.CertificateBuilder().subject_name(x509.Name(subject)).issuer_name(issuer[0].subject if issuer else x509.Name(subject))
    build = build.public_key(private.public_key()).serial_number(x509.random_serial_number()).not_valid_before(day(start)).not_valid_after(day(end))
    build = build.add_extension(x509.BasicConstraints(ca=ca, path_length=None), critical=True)
    build = build.add_extension(x509.KeyUsage(digital_signature=not ca, content_commitment=not ca, key_encipherment=not ca and isinstance(private, rsa.RSAPrivateKey), data_encipherment=False, key_agreement=not ca and not isinstance(private, rsa.RSAPrivateKey), key_cert_sign=ca, crl_sign=ca, encipher_only=False, decipher_only=False), critical=True)
    if not ca:
        build = build.add_extension(x509.ExtendedKeyUsage([usage]), critical=False)
        # Where a program could be made to call: never asked by Sioul when a message opens.
        build = build.add_extension(x509.CRLDistributionPoints([x509.DistributionPoint([x509.UniformResourceIdentifier("http://crl.example.org/list.crl")], None, None, None)]), critical=False)
    build = build.add_extension(x509.SubjectKeyIdentifier.from_public_key(private.public_key()), critical=False)
    if email:
        build = build.add_extension(x509.SubjectAlternativeName([x509.RFC822Name(email)]), critical=False)
    if policy:
        build = build.add_extension(x509.CertificatePolicies([x509.PolicyInformation(x509.ObjectIdentifier(policy), None)]), critical=False)
    if only:
        build = build.add_extension(x509.NameConstraints([x509.RFC822Name(only)], None), critical=True)
    signer = issuer[1] if issuer else private
    certificate = build.sign(signer, hashes.SHA256())
    (TMP / f"{name}.crt").write_bytes(certificate.public_bytes(serialization.Encoding.PEM))
    (TMP / f"{name}.key").write_bytes(private.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()))
    return certificate, private


def openssl(*args, data=None):
    # Signed the day the message says (faketime, https://github.com/wolfcw/libfaketime): a signature
    # made long before or after its message confirms nobody.
    done = subprocess.run(["faketime", "2026-09-30 08:58:00", "openssl", *args], input=data, capture_output=True, check=False)
    if done.returncode:
        raise SystemExit(f"openssl {' '.join(args)}\n{done.stderr.decode()}")
    return done.stdout


def base64(der):
    import base64 as b

    text = b.b64encode(der).decode()
    return "\r\n".join(text[i : i + 76] for i in range(0, len(text), 76)) + "\r\n"


def signed(name, who, *, inside=False, chain="between", options=(), sender=JANE, body=BODY, attached=False, verified=True, digest="sha256"):
    """One message, signed by `who` (or several) with OpenSSL, written as `<name>.eml`."""
    content = body.encode()
    whos = who if isinstance(who, list) else [who]
    args = ["cms", "-sign", "-binary", "-outform", "DER", "-md", digest]
    for one in whos:
        args += ["-signer", str(TMP / f"{one}.crt"), "-inkey", str(TMP / f"{one}.key")]
    if chain:
        args += ["-certfile", str(TMP / f"{chain}.crt")]
    if inside or attached:
        args += ["-nodetach"]
    der = openssl(*args, *options, data=content)
    if verified:
        (TMP / "sig.der").write_bytes(der)
        (TMP / "content").write_bytes(content)
        openssl("cms", "-verify", "-inform", "DER", "-in", str(TMP / "sig.der"), "-binary", "-CAfile", str(TMP / "root.crt"), "-certfile", str(TMP / "between.crt"), "-purpose", "smimesign", "-attime", str(int(day("2026-09-30").timestamp())), *([] if inside else ["-content", str(TMP / "content")]))
    head = HEAD.format(sender=sender, name=name) + "MIME-Version: 1.0\r\n"
    if inside:
        text = head + 'Content-Type: application/pkcs7-mime; smime-type=signed-data; name="smime.p7m"\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename="smime.p7m"\r\n\r\n' + base64(der)
    else:
        text = (
            head + 'Content-Type: multipart/signed; protocol="application/pkcs7-signature"; micalg=sha-256; boundary="b1"\r\n\r\nThis is an S/MIME signed message.\r\n\r\n--b1\r\n' + body
            + '\r\n--b1\r\nContent-Type: application/pkcs7-signature; name="smime.p7s"\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename="smime.p7s"\r\n\r\n' + base64(der) + "\r\n--b1--\r\n"
        )
    (OUT / f"{name}.eml").write_bytes(text.encode())


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    root = make("root", named("Example Mail Root", "Example Trust"), key(), None, ca=True)
    between = make("between", named("Example Mail CA", "Example Trust"), key(), root, ca=True)
    narrow = make("narrow", named("Example Narrow CA", "Example Trust"), key(), root, ca=True, only="example.org")
    other = make("other", named("Unknown Root", "Nobody"), key(), None, ca=True)
    people = named("Jeanne Martin")
    make("jeanne", people, key(), between, email="jeanne@example.org", policy="2.23.140.1.5.4.2")
    make("jeanne-p256", people, key("p256"), between, email="jeanne@example.org", policy="2.23.140.1.5.1.2")
    make("jeanne-legacy", people, key(), between, legacy="Jeanne@Example.org")
    make("jeanne-expired", people, key(), between, email="jeanne@example.org", end="2026-10-31")
    make("jeanne-past", people, key(), between, email="jeanne@example.org", end="2025-10-31")
    make("jeanne-tls", people, key(), between, email="jeanne@example.org", usage=ExtendedKeyUsageOID.SERVER_AUTH)
    make("jeanne-old", people, key("rsa1024"), between, email="jeanne@example.org")
    make("jeanne-narrow", people, key(), narrow, email="jeanne@example.org")
    make("jeanne-unknown", people, key(), other, email="jeanne@example.org")
    make("jeanne-unknown-2", people, key(), other, email="jeanne@example.org")
    make("paul", named("Paul Petit"), key(), between, email="paul@example.org")
    pss = ("-keyopt", "rsa_padding_mode:pss", "-keyopt", "rsa_pss_saltlen:32")

    signed("good", "jeanne")
    signed("inside", "jeanne", inside=True)
    signed("inside-stream", "jeanne", inside=True, options=("-stream", "-indef"))
    signed("pss", "jeanne", options=pss)
    signed("p256", "jeanne-p256")
    signed("legacy", "jeanne-legacy")
    signed("upper", "jeanne", sender="Jeanne Martin <JEANNE@example.ORG>")
    signed("expired-since", "jeanne-expired")
    signed("not-valid", "jeanne-past", verified=False)
    signed("tls-only", "jeanne-tls", verified=False)
    signed("narrow", "jeanne-narrow", chain="narrow", verified=False)
    signed("no-between", "jeanne", chain=None, verified=False)
    signed("unknown", "jeanne-unknown", chain="other", verified=False)
    signed("unknown-again", "jeanne-unknown", chain="other", verified=False)
    signed("unknown-renewed", "jeanne-unknown-2", chain="other", verified=False)
    signed("another-address", "paul")
    signed("two-senders", "jeanne", sender=JANE + ", Paul Petit <paul@example.org>")
    signed("two-signers", ["jeanne", "paul"])
    signed("sha1", "jeanne", digest="sha1")
    signed("small-key", "jeanne-old", verified=False)
    signed("no-attributes", "jeanne", options=("-noattr",))
    signed("carries-content", "jeanne", attached=True, verified=False)
    encrypted = openssl("cms", "-encrypt", "-binary", "-outform", "DER", "-aes128", str(TMP / "jeanne.crt"), data=BODY.encode())
    (OUT / "encrypted.eml").write_bytes((HEAD.format(sender=JANE, name="encrypted") + 'MIME-Version: 1.0\r\nContent-Type: application/pkcs7-mime; smime-type=enveloped-data; name="smime.p7m"\r\nContent-Transfer-Encoding: base64\r\n\r\n' + base64(encrypted)).encode())
    (OUT / "root.pem").write_bytes((TMP / "root.crt").read_bytes())
    (OUT / "unknown-root.pem").write_bytes((TMP / "other.crt").read_bytes())
    (OUT / "jeanne-unknown.pem").write_bytes((TMP / "jeanne-unknown.crt").read_bytes())
    self_made()
    print(len(list(OUT.iterdir())), "files")


PASSWORD = "porte bleue é 9"


def p12(name, who, *options, password=PASSWORD):
    args = ["pkcs12", "-export", "-in", str(TMP / f"{who}.crt"), "-inkey", str(TMP / f"{who}.key"), "-certfile", str(TMP / "above.crt"), "-name", "Mail"]
    (OUT / "own" / f"{name}.p12").write_bytes(openssl(*args, *options, "-passout", f"pass:{password}"))


def encrypted(name, whos, *options, body=BODY, check=None):
    """One message encrypted to `whos` by OpenSSL, and opened again by it with the last one's key."""
    args = ["cms", "-encrypt", "-binary", "-outform", "DER", *options]
    for one in whos:
        args += ["-recip", str(TMP / f"{one}.crt")]
        args += check or []
    der = openssl(*args, data=body.encode())
    (TMP / "sealed.der").write_bytes(der)
    clear = openssl("cms", "-decrypt", "-binary", "-inform", "DER", "-in", str(TMP / "sealed.der"), "-recip", str(TMP / f"{whos[-1]}.crt"), "-inkey", str(TMP / f"{whos[-1]}.key"))
    assert clear == body.encode(), name
    head = HEAD.format(sender=JANE, name=name) + 'MIME-Version: 1.0\r\nContent-Type: application/pkcs7-mime; smime-type=enveloped-data; name="smime.p7m"\r\nContent-Transfer-Encoding: base64\r\n\r\n'
    (OUT / "own" / f"{name}.eml").write_bytes((head + base64(der)).encode())


def self_made():
    """Lou's certificate, as `openssl req -x509` makes one: it says it may vouch for others."""
    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "26000", "-subj", "/CN=Lou Roux", "-addext", "subjectAltName=email:lou@example.org", "-keyout", str(TMP / "lou.key"), "-out", str(TMP / "lou.crt"))
    lou = x509.load_pem_x509_certificate((TMP / "lou.crt").read_bytes()), serialization.load_pem_private_key((TMP / "lou.key").read_bytes(), None)
    make("jeanne-by-lou", named("Jeanne Martin"), key(), lou, email="jeanne@example.org")
    signed("self-made", "lou", chain=None, sender="Lou Roux <lou@example.org>", verified=False)
    signed("self-made-gives", "jeanne-by-lou", chain="lou", verified=False)


def more_oaep():
    """OAEP with the other hashes, and with the mask's own (SHA-1, as some programs leave it)."""
    for name, digest, mask in (("oaep384", "sha384", "sha384"), ("oaep512", "sha512", "sha512"), ("oaep256-sha1", "sha256", "sha1")):
        encrypted(name, ["noa"], "-aes256", check=["-keyopt", "rsa_padding_mode:oaep", "-keyopt", f"rsa_oaep_md:{digest}", "-keyopt", f"rsa_mgf1_md:{mask}"])


def uneven():
    """A key whose two primes are not of the same length."""
    p, q = (int(openssl("prime", "-generate", "-bits", str(bits))) for bits in (1100, 948))
    d = pow(65537, -1, (p - 1) * (q - 1))
    numbers = rsa.RSAPrivateNumbers(p, q, d, d % (p - 1), d % (q - 1), pow(q, -1, p), rsa.RSAPublicNumbers(65537, p * q))
    lou, _ = make("uneven", named("Lou Roux"), numbers.private_key(), None, email="lou@example.org")
    (TMP / "above.crt").write_bytes(lou.public_bytes(serialization.Encoding.PEM))
    p12("uneven", "uneven")
    encrypted("uneven", ["uneven"], "-aes256")


def own():
    (OUT / "own").mkdir(parents=True, exist_ok=True)
    root = make("root", named("Example Mail Root", "Example Trust"), key(), None, ca=True)
    between = make("between", named("Example Mail CA", "Example Trust"), key(), root, ca=True)
    (TMP / "above.crt").write_bytes((TMP / "between.crt").read_bytes() + (TMP / "root.crt").read_bytes())
    noa = named("Noa Petit")
    make("noa", noa, key(), between, email="noa@example.net")
    make("noa-p256", noa, key("p256"), between, email="noa@example.net")
    make("noa-p384", noa, key("p384"), between, email="noa@example.net")
    make("paul", named("Paul Petit"), key(), between, email="paul@example.org")
    make("jeanne", named("Jeanne Martin"), key(), between, email="jeanne@example.org")
    make("nobody", named("No address"), key(), between)
    p12("rsa", "noa")
    p12("rsa-legacy", "noa", "-legacy")
    p12("rsa-des3", "noa", "-certpbe", "PBE-SHA1-3DES", "-keypbe", "PBE-SHA1-3DES", "-macalg", "sha1")
    p12("rsa-sha512", "noa", "-macalg", "sha512", "-certpbe", "AES-128-CBC", "-keypbe", "AES-192-CBC")
    p12("no-password", "noa", password="")
    p12("p256", "noa-p256")
    p12("p384", "noa-p384")
    p12("no-address", "nobody")
    # Another's, for what Sioul encrypts to two people.
    p12("paul", "paul")
    encrypted("aes128", ["noa"], "-aes128")
    encrypted("aes256", ["paul", "noa"], "-aes256")
    encrypted("des3", ["noa"], "-des3")
    encrypted("gcm", ["noa"], "-aes-256-gcm")
    encrypted("by-key", ["noa"], "-aes256", "-keyid")
    encrypted("streamed", ["noa"], "-aes256", "-stream", "-indef")
    encrypted("oaep", ["noa"], "-aes256", check=["-keyopt", "rsa_padding_mode:oaep"])
    encrypted("oaep256", ["noa"], "-aes256", check=["-keyopt", "rsa_padding_mode:oaep", "-keyopt", "rsa_oaep_md:sha256"])
    more_oaep()
    uneven()
    encrypted("ec256", ["noa-p256"], "-aes256")
    encrypted("ec256-sha256", ["noa-p256"], "-aes-128-gcm", check=["-keyopt", "ecdh_kdf_md:sha256"])
    encrypted("ec384", ["noa-p384"], "-aes256", check=["-keyopt", "ecdh_kdf_md:sha384"])
    encrypted("to-another", ["paul"], "-aes256")
    signed_inside = openssl("cms", "-sign", "-binary", "-nodetach", "-outform", "DER", "-md", "sha256", "-signer", str(TMP / "jeanne.crt"), "-inkey", str(TMP / "jeanne.key"), "-certfile", str(TMP / "between.crt"), data=BODY.encode())
    encrypted("signed", ["noa"], "-aes256", body="Content-Type: application/pkcs7-mime; smime-type=signed-data; name=smime.p7m\r\nContent-Transfer-Encoding: base64\r\n\r\n" + base64(signed_inside))
    # Someone else's From and Subject written inside: no header of the message.
    encrypted("headers-inside", ["noa"], "-aes256", body="From: boss@example.org\r\nSubject: Other\r\n" + BODY)
    (OUT / "own" / "root.pem").write_bytes((TMP / "root.crt").read_bytes())
    print(len(list((OUT / "own").iterdir())), "files")


if __name__ == "__main__":
    own() if "own" in sys.argv[1:] else self_made() if "self" in sys.argv[1:] else main()
