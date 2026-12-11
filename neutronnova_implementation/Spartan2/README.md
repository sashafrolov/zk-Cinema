# NeutronNova Implementation
This is an implementation of our system using the NeutronNova proof system. This was forked from Microsoft's [vega-prover](https://github.com/microsoft/vega-prover) project. 

All benchmarks were run with a BeeGFS filesystem on an HPC cluster (cluster name redacted for anonymity). We believe that any high performance striped filesystem should reproduce this paper's results, though we haven't validated it.

Some issues with the library at the time we implemented this system are documented in-code.
One notable issue is around in-circuit challenge derivation. Microsoft's implementations of
circuit frontends for the Spartan and NeutronNova proof system have methods for generating 
in-circuit random challenges based on previously committed parts of the witness as is required
for doing things like randomized fingerprinting inside of a SNARK circuit. However, at the time 
of the implementation, these methods were not properly "wired through". The libraries have code to do 
this challenge derivation internally but the corresponding frontend methods just don't work
correctly. Our circuits use fixed random challenges, and we have repeatedly asked the maintainers 
to fix this. We are aware of the issue, and it is primarily an issue with the frontend and backend of the NeutronNova proof system properly connecting to each other rather than the underlying cryptographic protocols.